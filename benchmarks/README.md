# Benchmarks

- Hardware: Apple M1 Pro
- Toolchain: rustc 1.100.1 (20ddd0171 2026-11-25)

## Metric

```bash
cargo bench --bench metric -- --quiet
# Or `just bench metric`
```

```text
counter(u64)::inc/metrics
                        time:   [7.1709 ns 7.1914 ns 7.2147 ns]
counter(u64)::inc/measured
                        time:   [2.1745 ns 2.2132 ns 2.2743 ns]
counter(u64)::inc/prometheus
                        time:   [2.2080 ns 2.3056 ns 2.5047 ns]
counter(u64)::inc/prometheus_client
                        time:   [2.1307 ns 2.1587 ns 2.1996 ns]
counter(u64)::inc/fastmetrics
                        time:   [2.1910 ns 2.1989 ns 2.2089 ns]

counter(u64)::saturating_inc/fastmetrics
                        time:   [2.5038 ns 2.5113 ns 2.5196 ns]

counter(f64)::inc/metrics
                        time:   [7.1537 ns 7.1781 ns 7.2070 ns]
counter(f64)::inc/prometheus
                        time:   [10.730 ns 10.816 ns 10.966 ns]
counter(f64)::inc/prometheus_client
                        time:   [5.5963 ns 5.6286 ns 5.6814 ns]
counter(f64)::inc/fastmetrics
                        time:   [5.6596 ns 5.6735 ns 5.6909 ns]

gauge(i64)::set/metrics time:   [7.2090 ns 7.2544 ns 7.3057 ns]
gauge(i64)::set/measured
                        time:   [994.47 ps 1.0159 ns 1.0424 ns]
gauge(i64)::set/prometheus
                        time:   [660.20 ps 679.17 ps 701.51 ps]
gauge(i64)::set/prometheus_client
                        time:   [1.8973 ns 1.9112 ns 1.9253 ns]
gauge(i64)::set/fastmetrics
                        time:   [704.34 ps 719.22 ps 737.53 ps]

gauge(i64)::inc_by/metrics
                        time:   [6.8558 ns 6.8924 ns 6.9380 ns]
gauge(i64)::inc_by/measured
                        time:   [2.1557 ns 2.1786 ns 2.2083 ns]
gauge(i64)::inc_by/prometheus
                        time:   [2.1532 ns 2.1732 ns 2.1970 ns]
gauge(i64)::inc_by/prometheus_client
                        time:   [2.3066 ns 2.3314 ns 2.3640 ns]
gauge(i64)::inc_by/fastmetrics
                        time:   [2.1617 ns 2.1809 ns 2.2044 ns]

gauge(i64)::saturating_inc_by/fastmetrics
                        time:   [4.1251 ns 4.1589 ns 4.1975 ns]

gauge(i64)::dec_by/metrics
                        time:   [6.8844 ns 6.9125 ns 6.9443 ns]
gauge(i64)::dec_by/measured
                        time:   [2.1752 ns 2.2050 ns 2.2431 ns]
gauge(i64)::dec_by/prometheus
                        time:   [2.1542 ns 2.1730 ns 2.1968 ns]
gauge(i64)::dec_by/prometheus_client
                        time:   [2.3137 ns 2.3288 ns 2.3460 ns]
gauge(i64)::dec_by/fastmetrics
                        time:   [2.1627 ns 2.1821 ns 2.2063 ns]

gauge(i64)::saturating_dec_by/fastmetrics
                        time:   [4.1300 ns 4.1558 ns 4.1844 ns]

gauge(f64)::set/metrics time:   [7.1768 ns 7.2664 ns 7.4118 ns]
gauge(f64)::set/measured
                        time:   [1.0003 ns 1.0136 ns 1.0296 ns]
gauge(f64)::set/prometheus
                        time:   [716.21 ps 734.42 ps 756.54 ps]
gauge(f64)::set/prometheus_client
                        time:   [1.8986 ns 1.9126 ns 1.9267 ns]
gauge(f64)::set/fastmetrics
                        time:   [741.08 ps 761.63 ps 786.75 ps]

gauge(f64)::inc_by/metrics
                        time:   [6.8446 ns 6.8738 ns 6.9062 ns]
gauge(f64)::inc_by/measured
                        time:   [10.824 ns 10.886 ns 10.964 ns]
gauge(f64)::inc_by/prometheus
                        time:   [10.739 ns 10.824 ns 10.965 ns]
gauge(f64)::inc_by/prometheus_client
                        time:   [5.7308 ns 5.7514 ns 5.7763 ns]
gauge(f64)::inc_by/fastmetrics
                        time:   [5.6889 ns 5.7097 ns 5.7326 ns]

gauge(f64)::dec_by/metrics
                        time:   [6.8664 ns 6.9145 ns 6.9783 ns]
gauge(f64)::dec_by/measured
                        time:   [10.759 ns 10.793 ns 10.833 ns]
gauge(f64)::dec_by/prometheus
                        time:   [10.739 ns 10.833 ns 10.976 ns]
gauge(f64)::dec_by/prometheus_client
                        time:   [5.8157 ns 5.8411 ns 5.8712 ns]
gauge(f64)::dec_by/fastmetrics
                        time:   [5.9825 ns 6.1175 ns 6.2919 ns]

histogram::observe/metrics
                        time:   [11.804 ns 11.938 ns 12.114 ns]
histogram::observe/measured
                        time:   [12.194 ns 12.310 ns 12.444 ns]
histogram::observe/prometheus
                        time:   [11.041 ns 11.088 ns 11.147 ns]
histogram::observe/prometheus_client
                        time:   [9.0129 ns 9.0690 ns 9.1324 ns]
histogram::observe/fastmetrics
                        time:   [5.7484 ns 5.7828 ns 5.8258 ns]
```

## Metric Family

```bash
cargo bench --bench family -- --quiet
# Or `just bench family`
```

Each group of families includes a counter (u64) family and a histogram family.

```text
family with empty labels/metrics_cached
                        time:   [13.143 ns 13.228 ns 13.322 ns]
family with empty labels/metrics_dynamic
                        time:   [55.848 ns 58.253 ns 61.184 ns]
family with empty labels/measured
                        time:   [11.867 ns 11.955 ns 12.063 ns]
family with empty labels/prometheus
                        time:   [24.308 ns 24.568 ns 24.947 ns]
family with empty labels/prometheus_client
                        time:   [27.854 ns 27.977 ns 28.118 ns]
family with empty labels/fastmetrics_cached
                        time:   [5.7386 ns 5.7634 ns 5.7913 ns]
family with empty labels/fastmetrics_fixed
                        time:   [7.8856 ns 7.9179 ns 7.9549 ns]
family with empty labels/fastmetrics_dynamic
                        time:   [15.802 ns 15.855 ns 15.915 ns]

family with custom labels/metrics_cached
                        time:   [11.338 ns 11.709 ns 12.255 ns]
family with custom labels/metrics_dynamic
                        time:   [106.55 ns 107.97 ns 110.21 ns]
family with custom labels/measured
                        time:   [11.143 ns 11.232 ns 11.360 ns]
family with custom labels/prometheus
                        time:   [25.302 ns 25.499 ns 25.778 ns]
family with custom labels/prometheus_client
                        time:   [37.695 ns 37.827 ns 37.968 ns]
family with custom labels/fastmetrics_cached
                        time:   [5.7497 ns 5.7884 ns 5.8401 ns]
family with custom labels/fastmetrics_fixed
                        time:   [8.5955 ns 8.6595 ns 8.7525 ns]
family with custom labels/fastmetrics_dynamic
                        time:   [17.519 ns 17.620 ns 17.736 ns]

family with [(&'static str, &'static str)] labels/prometheus_client
                        time:   [68.517 ns 68.895 ns 69.333 ns]
family with [(&'static str, &'static str)] labels/fastmetrics
                        time:   [44.334 ns 44.860 ns 45.762 ns]

family with Vec<(&'static str, &'static str)> labels/prometheus_client
                        time:   [87.589 ns 87.942 ns 88.335 ns]
family with Vec<(&'static str, &'static str)> labels/fastmetrics
                        time:   [60.765 ns 61.102 ns 61.508 ns]

family with Vec<(String, String)> labels/prometheus_client
                        time:   [109.19 ns 109.59 ns 110.09 ns]
family with Vec<(String, String)> labels/fastmetrics
                        time:   [84.877 ns 85.716 ns 86.976 ns]
```

## Text Encoding

```bash
cargo bench --bench text -- --quiet
# Or `just bench text`
```

Each group of metrics includes a counter (u64) and a histogram.

```text
text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 10 metrics * 100 times
                        time:   [3.6334 ms 3.8253 ms 4.0442 ms]
text::encode/measured (prometheus 0.0.4): 10 metrics * 100 times
                        time:   [208.19 µs 209.94 µs 211.79 µs]
text::encode/prometheus (prometheus 0.0.4): 10 metrics * 100 times
                        time:   [573.88 µs 587.95 µs 605.50 µs]
text::encode/prometheus_client (openmetrics 0.0.1): 10 metrics * 100 times
                        time:   [313.94 µs 316.06 µs 318.16 µs]
text::encode/fastmetrics (prometheus 0.0.4): 10 metrics * 100 times
                        time:   [116.37 µs 121.65 µs 131.08 µs]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 10 metrics * 100 times
                        time:   [115.24 µs 116.13 µs 117.24 µs]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 10 metrics * 100 times
                        time:   [115.97 µs 117.93 µs 120.64 µs]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 10 metrics * 100 times
                        time:   [130.31 µs 131.35 µs 132.46 µs]
text::encode/fastmetrics (openmetrics 0.0.1): 10 metrics * 100 times
                        time:   [116.57 µs 117.98 µs 119.95 µs]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 10 metrics * 100 times
                        time:   [116.29 µs 117.29 µs 118.41 µs]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 10 metrics * 100 times
                        time:   [116.39 µs 117.63 µs 118.85 µs]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 10 metrics * 100 times
                        time:   [137.07 µs 140.36 µs 144.78 µs]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 10 metrics * 1000 times
                        time:   [8.2585 ms 8.3823 ms 8.5198 ms]
text::encode/measured (prometheus 0.0.4): 10 metrics * 1000 times
                        time:   [220.69 µs 224.52 µs 229.63 µs]
text::encode/prometheus (prometheus 0.0.4): 10 metrics * 1000 times
                        time:   [633.60 µs 648.32 µs 670.00 µs]
text::encode/prometheus_client (openmetrics 0.0.1): 10 metrics * 1000 times
                        time:   [347.36 µs 361.76 µs 380.56 µs]
text::encode/fastmetrics (prometheus 0.0.4): 10 metrics * 1000 times
                        time:   [124.49 µs 125.89 µs 127.68 µs]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 10 metrics * 1000 times
                        time:   [127.42 µs 129.26 µs 131.47 µs]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 10 metrics * 1000 times
                        time:   [127.52 µs 128.79 µs 130.60 µs]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 10 metrics * 1000 times
                        time:   [144.05 µs 145.85 µs 147.86 µs]
text::encode/fastmetrics (openmetrics 0.0.1): 10 metrics * 1000 times
                        time:   [126.39 µs 127.17 µs 127.95 µs]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 10 metrics * 1000 times
                        time:   [129.04 µs 132.55 µs 137.06 µs]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 10 metrics * 1000 times
                        time:   [129.21 µs 132.62 µs 137.26 µs]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 10 metrics * 1000 times
                        time:   [149.86 µs 153.25 µs 157.97 µs]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 10 metrics * 10000 times
                        time:   [9.3702 ms 9.5556 ms 9.7943 ms]
text::encode/measured (prometheus 0.0.4): 10 metrics * 10000 times
                        time:   [222.33 µs 224.70 µs 228.57 µs]
text::encode/prometheus (prometheus 0.0.4): 10 metrics * 10000 times
                        time:   [654.81 µs 685.32 µs 723.21 µs]
text::encode/prometheus_client (openmetrics 0.0.1): 10 metrics * 10000 times
                        time:   [349.04 µs 357.67 µs 368.34 µs]
text::encode/fastmetrics (prometheus 0.0.4): 10 metrics * 10000 times
                        time:   [131.61 µs 135.42 µs 140.30 µs]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 10 metrics * 10000 times
                        time:   [125.54 µs 127.74 µs 130.92 µs]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 10 metrics * 10000 times
                        time:   [125.90 µs 128.21 µs 132.57 µs]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 10 metrics * 10000 times
                        time:   [143.17 µs 144.65 µs 146.22 µs]
text::encode/fastmetrics (openmetrics 0.0.1): 10 metrics * 10000 times
                        time:   [126.64 µs 127.46 µs 128.23 µs]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 10 metrics * 10000 times
                        time:   [125.97 µs 126.76 µs 127.74 µs]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 10 metrics * 10000 times
                        time:   [126.34 µs 127.09 µs 127.90 µs]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 10 metrics * 10000 times
                        time:   [146.67 µs 148.15 µs 150.04 µs]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 10 metrics * 100000 times
                        time:   [9.8496 ms 9.9999 ms 10.181 ms]
text::encode/measured (prometheus 0.0.4): 10 metrics * 100000 times
                        time:   [224.55 µs 228.27 µs 233.42 µs]
text::encode/prometheus (prometheus 0.0.4): 10 metrics * 100000 times
                        time:   [658.08 µs 712.13 µs 812.44 µs]
text::encode/prometheus_client (openmetrics 0.0.1): 10 metrics * 100000 times
                        time:   [378.27 µs 396.59 µs 417.17 µs]
text::encode/fastmetrics (prometheus 0.0.4): 10 metrics * 100000 times
                        time:   [129.85 µs 132.44 µs 135.98 µs]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 10 metrics * 100000 times
                        time:   [127.25 µs 128.18 µs 129.56 µs]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 10 metrics * 100000 times
                        time:   [128.44 µs 130.16 µs 132.32 µs]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 10 metrics * 100000 times
                        time:   [144.02 µs 146.09 µs 149.47 µs]
text::encode/fastmetrics (openmetrics 0.0.1): 10 metrics * 100000 times
                        time:   [129.74 µs 132.62 µs 136.29 µs]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 10 metrics * 100000 times
                        time:   [128.58 µs 132.27 µs 137.31 µs]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 10 metrics * 100000 times
                        time:   [129.44 µs 130.44 µs 131.53 µs]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 10 metrics * 100000 times
                        time:   [148.63 µs 149.37 µs 150.15 µs]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 100 metrics * 100 times
                        time:   [36.827 ms 37.451 ms 37.945 ms]
text::encode/measured (prometheus 0.0.4): 100 metrics * 100 times
                        time:   [2.0978 ms 2.1193 ms 2.1507 ms]
text::encode/prometheus (prometheus 0.0.4): 100 metrics * 100 times
                        time:   [5.9094 ms 5.9401 ms 5.9724 ms]
text::encode/prometheus_client (openmetrics 0.0.1): 100 metrics * 100 times
                        time:   [3.1316 ms 3.1426 ms 3.1540 ms]
text::encode/fastmetrics (prometheus 0.0.4): 100 metrics * 100 times
                        time:   [1.2248 ms 1.2393 ms 1.2584 ms]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 100 metrics * 100 times
                        time:   [1.2151 ms 1.2274 ms 1.2477 ms]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 100 metrics * 100 times
                        time:   [1.2288 ms 1.2553 ms 1.2976 ms]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 100 metrics * 100 times
                        time:   [1.3823 ms 1.4053 ms 1.4373 ms]
text::encode/fastmetrics (openmetrics 0.0.1): 100 metrics * 100 times
                        time:   [1.2276 ms 1.2436 ms 1.2648 ms]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 100 metrics * 100 times
                        time:   [1.2303 ms 1.2369 ms 1.2435 ms]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 100 metrics * 100 times
                        time:   [1.2374 ms 1.2432 ms 1.2489 ms]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 100 metrics * 100 times
                        time:   [1.4350 ms 1.4484 ms 1.4659 ms]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 100 metrics * 1000 times
                        time:   [85.136 ms 86.091 ms 87.158 ms]
text::encode/measured (prometheus 0.0.4): 100 metrics * 1000 times
                        time:   [2.2566 ms 2.2814 ms 2.3146 ms]
text::encode/prometheus (prometheus 0.0.4): 100 metrics * 1000 times
                        time:   [6.8740 ms 7.1804 ms 7.5511 ms]
text::encode/prometheus_client (openmetrics 0.0.1): 100 metrics * 1000 times
                        time:   [3.4165 ms 3.4952 ms 3.6021 ms]
text::encode/fastmetrics (prometheus 0.0.4): 100 metrics * 1000 times
                        time:   [1.3415 ms 1.3584 ms 1.3859 ms]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 100 metrics * 1000 times
                        time:   [1.3338 ms 1.3540 ms 1.3844 ms]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 100 metrics * 1000 times
                        time:   [1.3376 ms 1.3513 ms 1.3713 ms]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 100 metrics * 1000 times
                        time:   [1.4985 ms 1.5059 ms 1.5145 ms]
text::encode/fastmetrics (openmetrics 0.0.1): 100 metrics * 1000 times
                        time:   [1.3505 ms 1.3704 ms 1.3961 ms]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 100 metrics * 1000 times
                        time:   [1.3358 ms 1.3515 ms 1.3699 ms]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 100 metrics * 1000 times
                        time:   [1.3507 ms 1.3585 ms 1.3666 ms]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 100 metrics * 1000 times
                        time:   [1.5480 ms 1.5550 ms 1.5627 ms]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 100 metrics * 10000 times
                        time:   [96.517 ms 98.057 ms 100.17 ms]
text::encode/measured (prometheus 0.0.4): 100 metrics * 10000 times
                        time:   [2.2712 ms 2.2867 ms 2.3062 ms]
text::encode/prometheus (prometheus 0.0.4): 100 metrics * 10000 times
                        time:   [6.6299 ms 6.6799 ms 6.7442 ms]
text::encode/prometheus_client (openmetrics 0.0.1): 100 metrics * 10000 times
                        time:   [3.4694 ms 3.4984 ms 3.5334 ms]
text::encode/fastmetrics (prometheus 0.0.4): 100 metrics * 10000 times
                        time:   [1.3224 ms 1.3418 ms 1.3698 ms]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 100 metrics * 10000 times
                        time:   [1.3692 ms 1.5036 ms 1.7439 ms]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 100 metrics * 10000 times
                        time:   [1.3287 ms 1.3427 ms 1.3665 ms]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 100 metrics * 10000 times
                        time:   [1.4961 ms 1.5218 ms 1.5520 ms]
text::encode/fastmetrics (openmetrics 0.0.1): 100 metrics * 10000 times
                        time:   [1.3452 ms 1.3674 ms 1.4000 ms]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 100 metrics * 10000 times
                        time:   [1.3475 ms 1.3687 ms 1.4030 ms]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 100 metrics * 10000 times
                        time:   [1.3393 ms 1.3484 ms 1.3596 ms]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 100 metrics * 10000 times
                        time:   [1.5613 ms 1.6064 ms 1.6715 ms]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 100 metrics * 100000 times
                        time:   [108.60 ms 109.46 ms 110.43 ms]
text::encode/measured (prometheus 0.0.4): 100 metrics * 100000 times
                        time:   [2.2502 ms 2.2662 ms 2.2895 ms]
text::encode/prometheus (prometheus 0.0.4): 100 metrics * 100000 times
                        time:   [6.9782 ms 7.0659 ms 7.1698 ms]
text::encode/prometheus_client (openmetrics 0.0.1): 100 metrics * 100000 times
                        time:   [3.4164 ms 3.4518 ms 3.5051 ms]
text::encode/fastmetrics (prometheus 0.0.4): 100 metrics * 100000 times
                        time:   [1.3436 ms 1.3730 ms 1.4126 ms]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 100 metrics * 100000 times
                        time:   [1.3393 ms 1.3446 ms 1.3501 ms]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 100 metrics * 100000 times
                        time:   [1.3446 ms 1.3530 ms 1.3618 ms]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 100 metrics * 100000 times
                        time:   [1.5120 ms 1.5211 ms 1.5300 ms]
text::encode/fastmetrics (openmetrics 0.0.1): 100 metrics * 100000 times
                        time:   [1.3556 ms 1.3704 ms 1.3892 ms]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 100 metrics * 100000 times
                        time:   [1.3479 ms 1.3556 ms 1.3632 ms]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 100 metrics * 100000 times
                        time:   [1.3500 ms 1.3645 ms 1.3883 ms]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 100 metrics * 100000 times
                        time:   [1.5640 ms 1.5846 ms 1.6122 ms]
```

## Protobuf Encoding

- metrics-exporter-prometheus: use the [prost] crate for (prometheus) protobuf encoding
- measured: use [measured-prometheus-protobuf] for (prometheus) protobuf encoding
- prometheus: use the [protobuf] crate for (prometheus) protobuf encoding
- prometheus-client: use the [prost] crate for (prometheus) protobuf encoding
- fastmetrics: self-implemented wire encoder for (prometheus) protobuf encoding

[prost]: https://crates.io/crates/prost
[protobuf]: https://crates.io/crates/protobuf
[measured-prometheus-protobuf]: https://crates.io/crates/measured-prometheus-protobuf

```bash
cargo bench --bench protobuf -- --quiet
# Or `just bench protobuf`
```

Each group of metrics includes a counter (u64) and a histogram.

```text
protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 10 metrics * 100 times
                        time:   [3.1248 ms 3.3522 ms 3.7579 ms]
protobuf::encode/measured (self/prometheus): 10 metrics * 100 times
                        time:   [47.783 µs 48.179 µs 48.606 µs]
protobuf::encode/prometheus (protobuf/prometheus): 10 metrics * 100 times
                        time:   [171.25 µs 173.92 µs 176.88 µs]
protobuf::encode/prometheus_client (prost/prometheus): 10 metrics * 100 times
                        time:   [240.01 µs 244.35 µs 248.59 µs]
protobuf::encode/fastmetrics (self/prometheus): 10 metrics * 100 times
                        time:   [36.687 µs 37.836 µs 39.415 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 10 metrics * 1000 times
                        time:   [8.2815 ms 8.5424 ms 8.8875 ms]
protobuf::encode/measured (self/prometheus): 10 metrics * 1000 times
                        time:   [50.807 µs 50.997 µs 51.237 µs]
protobuf::encode/prometheus (protobuf/prometheus): 10 metrics * 1000 times
                        time:   [185.14 µs 186.88 µs 188.92 µs]
protobuf::encode/prometheus_client (prost/prometheus): 10 metrics * 1000 times
                        time:   [275.97 µs 281.65 µs 287.28 µs]
protobuf::encode/fastmetrics (self/prometheus): 10 metrics * 1000 times
                        time:   [39.492 µs 39.775 µs 40.096 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 10 metrics * 10000 times
                        time:   [9.3244 ms 9.4992 ms 9.6283 ms]
protobuf::encode/measured (self/prometheus): 10 metrics * 10000 times
                        time:   [50.953 µs 51.157 µs 51.370 µs]
protobuf::encode/prometheus (protobuf/prometheus): 10 metrics * 10000 times
                        time:   [188.06 µs 191.48 µs 196.86 µs]
protobuf::encode/prometheus_client (prost/prometheus): 10 metrics * 10000 times
                        time:   [266.40 µs 273.77 µs 282.65 µs]
protobuf::encode/fastmetrics (self/prometheus): 10 metrics * 10000 times
                        time:   [39.269 µs 39.495 µs 39.784 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 10 metrics * 100000 times
                        time:   [10.153 ms 10.400 ms 10.674 ms]
protobuf::encode/measured (self/prometheus): 10 metrics * 100000 times
                        time:   [52.515 µs 53.592 µs 54.942 µs]
protobuf::encode/prometheus (protobuf/prometheus): 10 metrics * 100000 times
                        time:   [184.10 µs 185.22 µs 186.34 µs]
protobuf::encode/prometheus_client (prost/prometheus): 10 metrics * 100000 times
                        time:   [264.13 µs 269.08 µs 273.78 µs]
protobuf::encode/fastmetrics (self/prometheus): 10 metrics * 100000 times
                        time:   [41.089 µs 41.409 µs 41.742 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 100 metrics * 100 times
                        time:   [32.659 ms 32.842 ms 33.094 ms]
protobuf::encode/measured (self/prometheus): 100 metrics * 100 times
                        time:   [484.24 µs 485.71 µs 487.21 µs]
protobuf::encode/prometheus (protobuf/prometheus): 100 metrics * 100 times
                        time:   [1.8549 ms 1.8709 ms 1.8871 ms]
protobuf::encode/prometheus_client (prost/prometheus): 100 metrics * 100 times
                        time:   [2.5516 ms 2.5775 ms 2.6050 ms]
protobuf::encode/fastmetrics (self/prometheus): 100 metrics * 100 times
                        time:   [349.49 µs 351.79 µs 354.33 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 100 metrics * 1000 times
                        time:   [85.328 ms 86.299 ms 87.533 ms]
protobuf::encode/measured (self/prometheus): 100 metrics * 1000 times
                        time:   [519.19 µs 522.79 µs 527.53 µs]
protobuf::encode/prometheus (protobuf/prometheus): 100 metrics * 1000 times
                        time:   [2.1293 ms 2.2157 ms 2.3349 ms]
protobuf::encode/prometheus_client (prost/prometheus): 100 metrics * 1000 times
                        time:   [2.7102 ms 2.7342 ms 2.7596 ms]
protobuf::encode/fastmetrics (self/prometheus): 100 metrics * 1000 times
                        time:   [375.00 µs 377.72 µs 380.64 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 100 metrics * 10000 times
                        time:   [97.526 ms 98.425 ms 99.435 ms]
protobuf::encode/measured (self/prometheus): 100 metrics * 10000 times
                        time:   [519.83 µs 522.09 µs 525.14 µs]
protobuf::encode/prometheus (protobuf/prometheus): 100 metrics * 10000 times
                        time:   [2.0012 ms 2.0241 ms 2.0529 ms]
protobuf::encode/prometheus_client (prost/prometheus): 100 metrics * 10000 times
                        time:   [2.7661 ms 2.7943 ms 2.8249 ms]
protobuf::encode/fastmetrics (self/prometheus): 100 metrics * 10000 times
                        time:   [374.79 µs 377.32 µs 381.27 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 100 metrics * 100000 times
                        time:   [105.36 ms 107.26 ms 109.53 ms]
protobuf::encode/measured (self/prometheus): 100 metrics * 100000 times
                        time:   [520.99 µs 523.33 µs 525.94 µs]
protobuf::encode/prometheus (protobuf/prometheus): 100 metrics * 100000 times
                        time:   [2.0192 ms 2.0371 ms 2.0577 ms]
protobuf::encode/prometheus_client (prost/prometheus): 100 metrics * 100000 times
                        time:   [2.8115 ms 2.8478 ms 2.8923 ms]
protobuf::encode/fastmetrics (self/prometheus): 100 metrics * 100000 times
                        time:   [403.18 µs 420.50 µs 447.69 µs]
```
