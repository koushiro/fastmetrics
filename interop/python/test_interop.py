import os
import subprocess
import sys
import unittest
from pathlib import Path

from prometheus_client import parser as prom_parser
from prometheus_client.openmetrics import parser as om_parser
from prometheus_client.samples import Timestamp


class InteropTest(unittest.TestCase):
    bin_path: str = ""

    @classmethod
    def setUpClass(cls) -> None:
        env_bin = os.environ.get("FASTMETRICS_INTEROP_BIN")
        if env_bin:
            cls.bin_path = env_bin
            return

        repo_root = Path(__file__).resolve().parents[2]
        subprocess.run(
            ["cargo", "build", "--quiet", "-p", "fastmetrics-interop"],
            cwd=repo_root,
            check=True,
        )
        exe = "fastmetrics-interop.exe" if sys.platform == "win32" else "fastmetrics-interop"
        cls.bin_path = str(repo_root / "target" / "debug" / exe)

    def run_fixture(self, *args: str) -> str:
        proc = subprocess.run(
            [self.bin_path, *args],
            capture_output=True,
            check=True,
        )
        return proc.stdout.decode("utf-8")

    @staticmethod
    def find_sample(family, name: str, labels: dict[str, str]):
        for sample in family.samples:
            if sample.name == name and sample.labels == labels:
                return sample
        raise AssertionError(
            f"sample {name}{labels} not found in family {family.name}: {family.samples}"
        )

    def test_prometheus_text_interop(self) -> None:
        for case in ("prometheus-0.0.4", "prometheus-1.0.0-utf8"):
            with self.subTest(case=case):
                text = self.run_fixture(case)
                families = {f.name: f for f in prom_parser.text_string_to_metric_families(text)}

                # Counter FixedFamily & help unescaping
                http = families["interop_http_requests"]
                self.assertEqual(http.type, "counter")
                self.assertEqual(
                    http.documentation,
                    'HTTP requests with "quotes", \\backslash\\ and\nnewline',
                )
                s_get = self.find_sample(
                    http,
                    "interop_http_requests_total",
                    {"env": "test", "method": "Get"},
                )
                self.assertEqual(s_get.value, 5.0)
                s_post = self.find_sample(
                    http,
                    "interop_http_requests_total",
                    {"env": "test", "method": "Post", "error": "true"},
                )
                self.assertEqual(s_post.value, 2.0)

                # Escaped & empty label values and omitted None label
                escaped = families["interop_escaped_gauge"]
                self.assertEqual(escaped.type, "gauge")
                s_esc = self.find_sample(
                    escaped,
                    "interop_escaped_gauge",
                    {"env": "test", "note": 'line1\n"quoted"\\slash', "empty": ""},
                )
                self.assertEqual(s_esc.value, 7.0)

                # Negative float gauge
                mem = families["interop_mem_delta_bytes"]
                self.assertEqual(mem.type, "gauge")
                self.assertEqual(
                    self.find_sample(mem, "interop_mem_delta_bytes", {"env": "test"}).value,
                    -12.5,
                )

                # Histogram
                req_dur = families["interop_request_duration_seconds"]
                self.assertEqual(req_dur.type, "histogram")
                self.assertEqual(
                    self.find_sample(
                        req_dur, "interop_request_duration_seconds_count", {"env": "test"}
                    ).value,
                    3.0,
                )
                self.assertEqual(
                    self.find_sample(
                        req_dur, "interop_request_duration_seconds_sum", {"env": "test"}
                    ).value,
                    3.0,
                )

                # Summary
                summary = families["interop_rpc_summary"]
                self.assertEqual(summary.type, "summary")
                self.assertEqual(
                    self.find_sample(
                        summary, "interop_rpc_summary", {"env": "test", "quantile": "0.99"}
                    ).value,
                    1.5,
                )
                self.assertEqual(
                    self.find_sample(summary, "interop_rpc_summary_count", {"env": "test"}).value,
                    10.0,
                )

                # Untyped (prometheus_client normalizes Prometheus 'untyped' to 'unknown')
                unknown = families["interop_external_signal"]
                self.assertEqual(unknown.type, "unknown")
                self.assertEqual(
                    self.find_sample(unknown, "interop_external_signal", {"env": "test"}).value,
                    99.0,
                )

                # LazyGroup single shared scrape
                self.assertEqual(
                    self.find_sample(
                        families["interop_lazy_calls"], "interop_lazy_calls_total", {"env": "test"}
                    ).value,
                    10.0,
                )
                self.assertEqual(
                    self.find_sample(
                        families["interop_lazy_ratio"], "interop_lazy_ratio", {"env": "test"}
                    ).value,
                    1.5,
                )

    def test_openmetrics_text_interop(self) -> None:
        for case in ("openmetrics-0.0.1", "openmetrics-1.0.0-utf8"):
            with self.subTest(case=case):
                text = self.run_fixture(case)
                families = {f.name: f for f in om_parser.text_string_to_metric_families(text)}

                # Counter _total normalization & help quote unescaping
                http = families["interop_http_requests"]
                self.assertEqual(http.type, "counter")
                self.assertEqual(
                    http.documentation,
                    'HTTP requests with "quotes", \\backslash\\ and\nnewline',
                )
                self.assertEqual(
                    self.find_sample(
                        http,
                        "interop_http_requests_total",
                        {"env": "test", "method": "Get"},
                    ).value,
                    5.0,
                )

                # Counter unit, exemplar, and created timestamp
                jobs = families["interop_jobs_items"]
                self.assertEqual(jobs.type, "counter")
                self.assertEqual(jobs.unit, "items")
                jobs_total = self.find_sample(jobs, "interop_jobs_items_total", {"env": "test"})
                self.assertEqual(jobs_total.value, 42.0)
                self.assertIsNotNone(jobs_total.exemplar)
                self.assertEqual(jobs_total.exemplar.value, 1.0)
                self.assertEqual(jobs_total.exemplar.labels, {"trace_id": "abc123"})
                self.assertEqual(jobs_total.exemplar.timestamp, Timestamp(1700000001, 250000000))
                jobs_created = self.find_sample(
                    jobs, "interop_jobs_items_created", {"env": "test"}
                )
                self.assertEqual(jobs_created.value, 1700000000.0)

                # Histogram bucket exemplar & unit
                rpc = families["interop_rpc_duration_seconds"]
                self.assertEqual(rpc.type, "histogram")
                self.assertEqual(rpc.unit, "seconds")
                b0 = self.find_sample(
                    rpc,
                    "interop_rpc_duration_seconds_bucket",
                    {"env": "test", "le": "0.1"},
                )
                self.assertEqual(b0.value, 1.0)
                self.assertIsNotNone(b0.exemplar)
                self.assertEqual(b0.exemplar.value, 0.05)
                self.assertEqual(b0.exemplar.labels, {"trace_id": "hist42"})
                self.assertEqual(b0.exemplar.timestamp, Timestamp(1700000001, 500000000))

                # StateSet
                state = families["interop_service_state"]
                self.assertEqual(state.type, "stateset")
                self.assertEqual(
                    self.find_sample(
                        state,
                        "interop_service_state",
                        {"env": "test", "interop_service_state": "Ready"},
                    ).value,
                    1.0,
                )
                self.assertEqual(
                    self.find_sample(
                        state,
                        "interop_service_state",
                        {"env": "test", "interop_service_state": "Starting"},
                    ).value,
                    0.0,
                )

                # Info
                info = families["interop_build"]
                self.assertEqual(info.type, "info")
                self.assertEqual(
                    self.find_sample(
                        info,
                        "interop_build_info",
                        {
                            "env": "test",
                            "version": "0.8.0",
                            "note": 'a"b\\c\nd',
                            "empty": "",
                        },
                    ).value,
                    1.0,
                )

                # GaugeHistogram
                gh = families["interop_queue_balance"]
                self.assertEqual(gh.type, "gaugehistogram")
                self.assertEqual(
                    self.find_sample(gh, "interop_queue_balance_gcount", {"env": "test"}).value,
                    3.0,
                )
                self.assertEqual(
                    self.find_sample(gh, "interop_queue_balance_gsum", {"env": "test"}).value,
                    2.5,
                )

                # Unknown
                unknown = families["interop_external_signal"]
                self.assertEqual(unknown.type, "unknown")
                self.assertEqual(
                    self.find_sample(unknown, "interop_external_signal", {"env": "test"}).value,
                    99.0,
                )

    def test_utf8_and_escaping_schemes_interop(self) -> None:
        prom_cases = (
            "utf8-prometheus-1.0.0-utf8",
            "utf8-prometheus-1.0.0-underscores",
            "utf8-prometheus-1.0.0-dots",
            "utf8-prometheus-1.0.0-values",
        )
        for case in prom_cases:
            with self.subTest(case=case):
                text = self.run_fixture(case)
                families = {f.name: f for f in prom_parser.text_string_to_metric_families(text)}
                self.assertEqual(len(families), 3)
                if case.endswith("-utf8"):
                    s = self.find_sample(
                        families["http.request.latency"],
                        "http.request.latency",
                        {"cluster.id": "prod-1", "service.name": "api.v1", "region.区域": "cn-east"},
                    )
                    self.assertEqual(s.value, 1.25)

        om_cases = (
            "utf8-openmetrics-1.0.0-utf8",
            "utf8-openmetrics-1.0.0-underscores",
            "utf8-openmetrics-1.0.0-dots",
            "utf8-openmetrics-1.0.0-values",
        )
        for case in om_cases:
            with self.subTest(case=case):
                text = self.run_fixture(case)
                families = {f.name: f for f in om_parser.text_string_to_metric_families(text)}
                self.assertEqual(len(families), 3)
                if case.endswith("-utf8"):
                    s = self.find_sample(
                        families["http.request.latency"],
                        "http.request.latency",
                        {"cluster.id": "prod-1", "service.name": "api.v1", "region.区域": "cn-east"},
                    )
                    self.assertEqual(s.value, 1.25)


if __name__ == "__main__":
    unittest.main()
