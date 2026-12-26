package interop_test

import (
	"bytes"
	"errors"
	"io"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"testing"

	dto "github.com/prometheus/client_model/go"
	"github.com/prometheus/common/expfmt"
	"github.com/prometheus/common/model"
	"github.com/prometheus/prometheus/model/exemplar"
	"github.com/prometheus/prometheus/model/labels"
	"github.com/prometheus/prometheus/model/textparse"
)

var interopBin string

func TestMain(m *testing.M) {
	if bin := os.Getenv("FASTMETRICS_INTEROP_BIN"); bin != "" {
		interopBin = bin
	} else {
		root, err := filepath.Abs(filepath.Join("..", ".."))
		if err != nil {
			panic(err)
		}
		cmd := exec.Command("cargo", "build", "--quiet", "-p", "fastmetrics-interop")
		cmd.Dir = root
		cmd.Stdout = os.Stdout
		cmd.Stderr = os.Stderr
		if err := cmd.Run(); err != nil {
			panic(err)
		}
		binName := "fastmetrics-interop"
		if runtime.GOOS == "windows" {
			binName += ".exe"
		}
		interopBin = filepath.Join(root, "target", "debug", binName)
	}
	os.Exit(m.Run())
}

func runFixture(t *testing.T, args ...string) []byte {
	t.Helper()
	cmd := exec.Command(interopBin, args...)
	out, err := cmd.Output()
	if err != nil {
		var exitErr *exec.ExitError
		if errors.As(err, &exitErr) {
			t.Fatalf("fastmetrics-interop %v failed: %v\nstderr: %s", args, err, exitErr.Stderr)
		}
		t.Fatalf("fastmetrics-interop %v failed: %v", args, err)
	}
	return out
}

type parsedSample struct {
	labels   map[string]string
	value    float64
	exemplar *exemplar.Exemplar
}

type parsedStream struct {
	types   map[string]model.MetricType
	helps   map[string]string
	units   map[string]string
	samples []parsedSample
}

func parseWithTextparse(t *testing.T, payload []byte, contentType string) parsedStream {
	t.Helper()
	st := labels.NewSymbolTable()
	p, err := textparse.New(payload, contentType, st, textparse.ParserOptions{
		EnableTypeAndUnitLabels: false,
	})
	if err != nil {
		t.Fatalf("textparse.New(%q) failed: %v", contentType, err)
	}

	res := parsedStream{
		types: make(map[string]model.MetricType),
		helps: make(map[string]string),
		units: make(map[string]string),
	}

	for {
		entry, err := p.Next()
		if errors.Is(err, io.EOF) {
			break
		}
		if err != nil {
			t.Fatalf("textparse.Next(%q) failed: %v\npayload:\n%s", contentType, err, string(payload))
		}

		switch entry {
		case textparse.EntryType:
			name, typ := p.Type()
			res.types[string(name)] = typ
		case textparse.EntryHelp:
			name, help := p.Help()
			res.helps[string(name)] = string(help)
		case textparse.EntryUnit:
			name, unit := p.Unit()
			res.units[string(name)] = string(unit)
		case textparse.EntrySeries:
			_, _, val := p.Series()
			var lbls labels.Labels
			p.Labels(&lbls)
			m := make(map[string]string, lbls.Len())
			lbls.Range(func(l labels.Label) {
				m[l.Name] = l.Value
			})
			var ex exemplar.Exemplar
			var exPtr *exemplar.Exemplar
			if p.Exemplar(&ex) {
				exCopy := ex
				exPtr = &exCopy
			}
			res.samples = append(res.samples, parsedSample{
				labels:   m,
				value:    val,
				exemplar: exPtr,
			})
		}
	}
	return res
}

func findSample(t *testing.T, samples []parsedSample, expected map[string]string) parsedSample {
	t.Helper()
	for _, s := range samples {
		if len(s.labels) != len(expected) {
			continue
		}
		match := true
		for k, v := range expected {
			if s.labels[k] != v {
				match = false
				break
			}
		}
		if match {
			return s
		}
	}
	t.Fatalf("sample with labels %v not found among %d samples", expected, len(samples))
	return parsedSample{}
}

func TestPrometheusTextInterop(t *testing.T) {
	for _, tc := range []string{"prometheus-0.0.4", "prometheus-1.0.0-utf8"} {
		t.Run(tc, func(t *testing.T) {
			payload := runFixture(t, tc)
			contentType := strings.TrimSpace(string(runFixture(t, "content-type", tc)))

			// 1. Parse via Prometheus Server's textparse
			stream := parseWithTextparse(t, payload, contentType)
			if got := stream.types["interop_http_requests_total"]; got != model.MetricTypeCounter {
				t.Fatalf("expected counter type, got %q", got)
			}
			if got := stream.types["interop_external_signal"]; got != model.MetricTypeUnknown {
				t.Fatalf("expected unknown/untyped type, got %q", got)
			}
			if got := stream.helps["interop_http_requests_total"]; got != "HTTP requests with \"quotes\", \\backslash\\ and\nnewline" {
				t.Fatalf("unexpected help text: %q", got)
			}

			s := findSample(t, stream.samples, map[string]string{
				"__name__": "interop_http_requests_total",
				"env":      "test",
				"method":   "Get",
			})
			if s.value != 5 {
				t.Fatalf("expected 5, got %v", s.value)
			}

			escaped := findSample(t, stream.samples, map[string]string{
				"__name__": "interop_escaped_gauge",
				"env":      "test",
				"note":     "line1\n\"quoted\"\\slash",
				"empty":    "",
			})
			if escaped.value != 7 {
				t.Fatalf("expected 7, got %v", escaped.value)
			}

			// 2. Parse via expfmt.TextParser into dto.MetricFamily
			parser := expfmt.NewTextParser(model.UTF8Validation)
			families, err := parser.TextToMetricFamilies(bytes.NewReader(payload))
			if err != nil {
				t.Fatalf("expfmt.TextToMetricFamilies failed: %v", err)
			}
			if len(families) != 10 {
				t.Fatalf("expected 10 metric families, got %d", len(families))
			}
			hist := families["interop_request_duration_seconds"].GetMetric()[0].GetHistogram()
			if hist.GetSampleCount() != 3 || hist.GetSampleSum() != 3.0 {
				t.Fatalf("unexpected histogram count=%d sum=%v", hist.GetSampleCount(), hist.GetSampleSum())
			}
			summary := families["interop_rpc_summary"].GetMetric()[0].GetSummary()
			if summary.GetSampleCount() != 10 || summary.GetSampleSum() != 4.5 {
				t.Fatalf("unexpected summary count=%d sum=%v", summary.GetSampleCount(), summary.GetSampleSum())
			}
		})
	}
}

func TestOpenMetricsTextInterop(t *testing.T) {
	for _, tc := range []string{"openmetrics-0.0.1", "openmetrics-1.0.0-utf8"} {
		t.Run(tc, func(t *testing.T) {
			payload := runFixture(t, tc)
			contentType := strings.TrimSpace(string(runFixture(t, "content-type", tc)))

			stream := parseWithTextparse(t, payload, contentType)

			// Counter _total family header normalization
			if got := stream.types["interop_http_requests"]; got != model.MetricTypeCounter {
				t.Fatalf("expected normalized counter family 'interop_http_requests', got %q", got)
			}
			if got := stream.helps["interop_http_requests"]; got != "HTTP requests with \"quotes\", \\backslash\\ and\nnewline" {
				t.Fatalf("unexpected OpenMetrics help text: %q", got)
			}
			if got := stream.units["interop_jobs_items"]; got != "items" {
				t.Fatalf("expected unit 'items', got %q", got)
			}
			if got := stream.types["interop_service_state"]; got != model.MetricTypeStateset {
				t.Fatalf("expected stateset, got %q", got)
			}
			if got := stream.types["interop_build"]; got != model.MetricTypeInfo {
				t.Fatalf("expected info, got %q", got)
			}
			if got := stream.types["interop_queue_balance"]; got != model.MetricTypeGaugeHistogram {
				t.Fatalf("expected gaugehistogram, got %q", got)
			}

			// Counter exemplar
			jobs := findSample(t, stream.samples, map[string]string{
				"__name__": "interop_jobs_items_total",
				"env":      "test",
			})
			if jobs.value != 42 {
				t.Fatalf("expected jobs=42, got %v", jobs.value)
			}
			if jobs.exemplar == nil || jobs.exemplar.Value != 1.0 || jobs.exemplar.Labels.Get("trace_id") != "abc123" {
				t.Fatalf("unexpected counter exemplar: %+v", jobs.exemplar)
			}

			// Histogram bucket exemplar
			rpcBucket := findSample(t, stream.samples, map[string]string{
				"__name__": "interop_rpc_duration_seconds_bucket",
				"env":      "test",
				"le":       "0.1",
			})
			if rpcBucket.value != 1 {
				t.Fatalf("expected bucket 0.1 count 1, got %v", rpcBucket.value)
			}
			if rpcBucket.exemplar == nil || rpcBucket.exemplar.Value != 0.05 || rpcBucket.exemplar.Labels.Get("trace_id") != "hist42" {
				t.Fatalf("unexpected histogram exemplar: %+v", rpcBucket.exemplar)
			}

			// Info sample with escaped label values
			info := findSample(t, stream.samples, map[string]string{
				"__name__": "interop_build_info",
				"env":      "test",
				"version":  "0.8.0",
				"note":     "a\"b\\c\nd",
				"empty":    "",
			})
			if info.value != 1 {
				t.Fatalf("expected info value 1, got %v", info.value)
			}

			// StateSet active state
			ready := findSample(t, stream.samples, map[string]string{
				"__name__":              "interop_service_state",
				"env":                   "test",
				"interop_service_state": "Ready",
			})
			if ready.value != 1 {
				t.Fatalf("expected Ready=1, got %v", ready.value)
			}

			// LazyGroup shared single scrape sample
			lazyCalls := findSample(t, stream.samples, map[string]string{
				"__name__": "interop_lazy_calls_total",
				"env":      "test",
			})
			lazyRatio := findSample(t, stream.samples, map[string]string{
				"__name__": "interop_lazy_ratio",
				"env":      "test",
			})
			if lazyCalls.value != 10 || lazyRatio.value != 1.5 {
				t.Fatalf("unexpected lazy group values: calls=%v ratio=%v", lazyCalls.value, lazyRatio.value)
			}
		})
	}
}

func TestUtf8AndEscapingSchemesInterop(t *testing.T) {
	cases := []string{
		"utf8-prometheus-1.0.0-utf8",
		"utf8-prometheus-1.0.0-underscores",
		"utf8-prometheus-1.0.0-dots",
		"utf8-prometheus-1.0.0-values",
		"utf8-openmetrics-1.0.0-utf8",
		"utf8-openmetrics-1.0.0-underscores",
		"utf8-openmetrics-1.0.0-dots",
		"utf8-openmetrics-1.0.0-values",
	}

	for _, tc := range cases {
		t.Run(tc, func(t *testing.T) {
			payload := runFixture(t, tc)
			contentType := strings.TrimSpace(string(runFixture(t, "content-type", tc)))

			stream := parseWithTextparse(t, payload, contentType)
			if len(stream.samples) != 3 {
				t.Fatalf("expected 3 samples for %s, got %d\npayload:\n%s", tc, len(stream.samples), string(payload))
			}

			// For allow-utf-8, verify exact UTF-8 metric and label names round-trip through Prometheus 3.x textparse.
			if strings.HasSuffix(tc, "-utf8") {
				s := findSample(t, stream.samples, map[string]string{
					"__name__":     "http.request.latency",
					"cluster.id":   "prod-1",
					"service.name": "api.v1",
					"region.区域":    "cn-east",
				})
				if s.value != 1.25 {
					t.Fatalf("expected 1.25, got %v", s.value)
				}

				space := findSample(t, stream.samples, map[string]string{
					"__name__":   "queue depth",
					"cluster.id": "prod-1",
				})
				if space.value != 3 {
					t.Fatalf("expected 3, got %v", space.value)
				}
			}
		})
	}
}

func TestProtobufInterop(t *testing.T) {
	payload := runFixture(t, "protobuf")
	contentType := strings.TrimSpace(string(runFixture(t, "content-type", "protobuf")))

	format := expfmt.NewFormat(expfmt.TypeProtoDelim)
	if !strings.Contains(contentType, "application/vnd.google.protobuf") {
		t.Fatalf("unexpected protobuf content-type: %q", contentType)
	}

	dec := expfmt.NewDecoder(bytes.NewReader(payload), format)
	families := make(map[string]*dto.MetricFamily)
	for {
		var mf dto.MetricFamily
		err := dec.Decode(&mf)
		if errors.Is(err, io.EOF) {
			break
		}
		if err != nil {
			t.Fatalf("expfmt protobuf decode failed: %v", err)
		}
		families[mf.GetName()] = &mf
	}

	if len(families) != 13 {
		t.Fatalf("expected 13 protobuf families, got %d", len(families))
	}

	// Counter FixedFamily + raw UTF-8 help text
	http := families["interop_http_requests_total"]
	if http.GetType() != dto.MetricType_COUNTER {
		t.Fatalf("expected COUNTER, got %v", http.GetType())
	}
	if http.GetHelp() != "HTTP requests with \"quotes\", \\backslash\\ and\nnewline" {
		t.Fatalf("unexpected raw UTF-8 help: %q", http.GetHelp())
	}
	if len(http.GetMetric()) != 2 || http.GetMetric()[0].GetCounter().GetValue() != 5 || http.GetMetric()[1].GetCounter().GetValue() != 2 {
		t.Fatalf("unexpected http counter metrics: %+v", http.GetMetric())
	}

	// Counter with unit, exemplar, and created_timestamp
	jobs := families["interop_jobs_items"]
	if jobs.GetUnit() != "items" {
		t.Fatalf("expected unit 'items', got %q", jobs.GetUnit())
	}
	jobsCounter := jobs.GetMetric()[0].GetCounter()
	if jobsCounter.GetValue() != 42 {
		t.Fatalf("expected 42, got %v", jobsCounter.GetValue())
	}
	if jobsCounter.GetExemplar().GetValue() != 1.0 || jobsCounter.GetExemplar().GetLabel()[0].GetValue() != "abc123" {
		t.Fatalf("unexpected counter exemplar: %+v", jobsCounter.GetExemplar())
	}
	if jobsCounter.GetCreatedTimestamp().GetSeconds() != 1_700_000_000 {
		t.Fatalf("unexpected created timestamp: %+v", jobsCounter.GetCreatedTimestamp())
	}

	// Histogram with bucket exemplar and +Inf bucket
	rpc := families["interop_rpc_duration_seconds"]
	if rpc.GetType() != dto.MetricType_HISTOGRAM || rpc.GetUnit() != "seconds" {
		t.Fatalf("unexpected rpc histogram metadata: type=%v unit=%q", rpc.GetType(), rpc.GetUnit())
	}
	rpcHist := rpc.GetMetric()[0].GetHistogram()
	if rpcHist.GetSampleCount() != 4 || rpcHist.GetSampleSum() != 2.5 {
		t.Fatalf("unexpected rpc histogram count=%d sum=%v", rpcHist.GetSampleCount(), rpcHist.GetSampleSum())
	}
	if !math.IsInf(rpcHist.GetBucket()[2].GetUpperBound(), 1) || rpcHist.GetBucket()[2].GetCumulativeCount() != 4 {
		t.Fatalf("unexpected +Inf bucket: %+v", rpcHist.GetBucket()[2])
	}
	if rpcHist.GetBucket()[0].GetExemplar().GetValue() != 0.05 {
		t.Fatalf("unexpected bucket exemplar: %+v", rpcHist.GetBucket()[0].GetExemplar())
	}

	// Summary
	summary := families["interop_rpc_summary"]
	if summary.GetType() != dto.MetricType_SUMMARY || summary.GetMetric()[0].GetSummary().GetSampleCount() != 10 {
		t.Fatalf("unexpected summary: %+v", summary)
	}

	// Untyped
	if families["interop_external_signal"].GetType() != dto.MetricType_UNTYPED {
		t.Fatalf("expected UNTYPED")
	}

	// GaugeHistogram
	gh := families["interop_queue_balance"]
	if gh.GetType() != dto.MetricType_GAUGE_HISTOGRAM || gh.GetMetric()[0].GetHistogram().GetSampleSum() != 2.5 {
		t.Fatalf("unexpected gauge histogram: %+v", gh)
	}

	// Info
	info := families["interop_build_info"]
	if info.GetType() != dto.MetricType_GAUGE || info.GetMetric()[0].GetGauge().GetValue() != 1.0 {
		t.Fatalf("unexpected info metric: %+v", info)
	}
}
