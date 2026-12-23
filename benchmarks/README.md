# Benchmarks

- Hardware: Apple M1 Pro
- Toolchain: rustc 1.100.0 (0ef1bc386 2026-11-09)

## Metric

```bash
cargo bench --bench metric -- --quiet
# Or `just bench metric`
```

```text
counter(u64)::inc/metrics
                        time:   [7.5099 ns 7.5893 ns 7.6778 ns]
counter(u64)::inc/measured
                        time:   [2.2583 ns 2.2959 ns 2.3496 ns]
counter(u64)::inc/prometheus
                        time:   [2.2976 ns 2.3292 ns 2.3661 ns]
counter(u64)::inc/prometheus_client
                        time:   [2.1800 ns 2.1994 ns 2.2209 ns]
counter(u64)::inc/fastmetrics
                        time:   [2.2744 ns 2.3194 ns 2.3912 ns]

counter(u64)::saturating_inc/fastmetrics
                        time:   [2.7119 ns 2.8435 ns 3.0029 ns]

counter(f64)::inc/metrics
                        time:   [7.4639 ns 7.6238 ns 7.8091 ns]
counter(f64)::inc/prometheus
                        time:   [11.165 ns 11.299 ns 11.442 ns]
counter(f64)::inc/prometheus_client
                        time:   [5.7144 ns 5.7910 ns 5.8998 ns]
counter(f64)::inc/fastmetrics
                        time:   [5.7655 ns 5.8023 ns 5.8468 ns]

gauge(i64)::set/metrics time:   [7.3444 ns 7.4482 ns 7.5716 ns]
gauge(i64)::set/measured
                        time:   [1.0306 ns 1.0522 ns 1.0770 ns]
gauge(i64)::set/prometheus
                        time:   [667.00 ps 689.17 ps 717.00 ps]
gauge(i64)::set/prometheus_client
                        time:   [1.9762 ns 2.0112 ns 2.0522 ns]
gauge(i64)::set/fastmetrics
                        time:   [739.36 ps 767.63 ps 803.50 ps]

gauge(i64)::inc_by/metrics
                        time:   [7.2633 ns 7.5162 ns 7.8364 ns]
gauge(i64)::inc_by/measured
                        time:   [2.3245 ns 2.4368 ns 2.5976 ns]
gauge(i64)::inc_by/prometheus
                        time:   [2.2383 ns 2.2679 ns 2.3039 ns]
gauge(i64)::inc_by/prometheus_client
                        time:   [2.4112 ns 2.4614 ns 2.5178 ns]
gauge(i64)::inc_by/fastmetrics
                        time:   [2.2446 ns 2.2857 ns 2.3324 ns]

gauge(i64)::saturating_inc_by/fastmetrics
                        time:   [3.1874 ns 3.2141 ns 3.2448 ns]

gauge(i64)::dec_by/metrics
                        time:   [7.0692 ns 7.2089 ns 7.3988 ns]
gauge(i64)::dec_by/measured
                        time:   [2.2099 ns 2.2384 ns 2.2709 ns]
gauge(i64)::dec_by/prometheus
                        time:   [2.1975 ns 2.2186 ns 2.2462 ns]
gauge(i64)::dec_by/prometheus_client
                        time:   [2.3595 ns 2.3954 ns 2.4352 ns]
gauge(i64)::dec_by/fastmetrics
                        time:   [2.2014 ns 2.2273 ns 2.2581 ns]

gauge(i64)::saturating_dec_by/fastmetrics
                        time:   [3.2372 ns 3.3205 ns 3.4462 ns]

gauge(f64)::set/metrics time:   [7.2820 ns 7.3314 ns 7.3927 ns]
gauge(f64)::set/measured
                        time:   [1.0276 ns 1.0502 ns 1.0764 ns]
gauge(f64)::set/prometheus
                        time:   [734.83 ps 756.01 ps 789.27 ps]
gauge(f64)::set/prometheus_client
                        time:   [1.9451 ns 1.9852 ns 2.0379 ns]
gauge(f64)::set/fastmetrics
                        time:   [775.69 ps 829.23 ps 916.90 ps]

gauge(f64)::inc_by/metrics
                        time:   [7.0837 ns 7.1846 ns 7.3278 ns]
gauge(f64)::inc_by/measured
                        time:   [11.381 ns 11.836 ns 12.358 ns]
gauge(f64)::inc_by/prometheus
                        time:   [11.855 ns 12.822 ns 14.091 ns]
gauge(f64)::inc_by/prometheus_client
                        time:   [6.2138 ns 6.3652 ns 6.5513 ns]
gauge(f64)::inc_by/fastmetrics
                        time:   [6.0593 ns 6.3381 ns 6.6831 ns]

gauge(f64)::dec_by/metrics
                        time:   [7.1776 ns 7.4171 ns 7.8012 ns]
gauge(f64)::dec_by/measured
                        time:   [10.963 ns 11.058 ns 11.184 ns]
gauge(f64)::dec_by/prometheus
                        time:   [10.866 ns 11.162 ns 11.708 ns]
gauge(f64)::dec_by/prometheus_client
                        time:   [5.9557 ns 6.0057 ns 6.0603 ns]
gauge(f64)::dec_by/fastmetrics
                        time:   [5.7921 ns 5.8439 ns 5.9064 ns]

histogram::observe/metrics
                        time:   [12.778 ns 13.367 ns 14.232 ns]
histogram::observe/measured
                        time:   [12.420 ns 12.681 ns 12.983 ns]
histogram::observe/prometheus
                        time:   [11.980 ns 12.255 ns 12.572 ns]
histogram::observe/prometheus_client
                        time:   [9.5885 ns 9.9521 ns 10.417 ns]
histogram::observe/fastmetrics
                        time:   [5.9240 ns 6.0660 ns 6.2802 ns]
```

## Metric Family

```bash
cargo bench --bench family -- --quiet
# Or `just bench family`
```

Each group of families includes a counter (u64) family and a histogram family.

```text
family with empty labels/metrics_cached
                        time:   [14.972 ns 17.426 ns 20.221 ns]
family with empty labels/metrics_dynamic
                        time:   [56.026 ns 58.862 ns 62.856 ns]
family with empty labels/measured
                        time:   [13.475 ns 13.799 ns 14.149 ns]
family with empty labels/prometheus
                        time:   [25.222 ns 25.509 ns 25.852 ns]
family with empty labels/prometheus_client
                        time:   [29.040 ns 29.598 ns 30.289 ns]
family with empty labels/fastmetrics_cached
                        time:   [6.1600 ns 6.2688 ns 6.4078 ns]
family with empty labels/fastmetrics_dynamic
                        time:   [18.685 ns 19.098 ns 19.579 ns]

family with custom labels/metrics_cached
                        time:   [12.122 ns 12.667 ns 13.510 ns]
family with custom labels/metrics_dynamic
                        time:   [111.66 ns 113.93 ns 116.69 ns]
family with custom labels/measured
                        time:   [12.775 ns 13.078 ns 13.478 ns]
family with custom labels/prometheus
                        time:   [26.306 ns 26.917 ns 27.707 ns]
family with custom labels/prometheus_client
                        time:   [39.354 ns 40.987 ns 43.113 ns]
family with custom labels/fastmetrics_cached
                        time:   [6.4159 ns 6.6907 ns 7.0108 ns]
family with custom labels/fastmetrics_dynamic
                        time:   [20.660 ns 21.331 ns 22.139 ns]

family with [(&'static str, &'static str)] labels/prometheus_client
                        time:   [72.626 ns 76.258 ns 81.465 ns]
family with [(&'static str, &'static str)] labels/fastmetrics
                        time:   [54.066 ns 56.078 ns 58.782 ns]

family with Vec<(&'static str, &'static str)> labels/prometheus_client
                        time:   [104.39 ns 109.41 ns 114.75 ns]
family with Vec<(&'static str, &'static str)> labels/fastmetrics
                        time:   [66.527 ns 67.687 ns 69.269 ns]

family with Vec<(String, String)> labels/prometheus_client
                        time:   [112.26 ns 113.16 ns 114.21 ns]
family with Vec<(String, String)> labels/fastmetrics
                        time:   [90.811 ns 92.242 ns 93.997 ns]
```

## Text Encoding

```bash
cargo bench --bench text  -- --quiet
# Or `just bench text`
```

Each group of metrics includes a counter (u64) and a histogram.

```text
text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 10 metrics * 100 times
                        time:   [3.4135 ms 3.5313 ms 3.6638 ms]
text::encode/measured (prometheus 0.0.4): 10 metrics * 100 times
                        time:   [201.92 µs 202.95 µs 204.04 µs]
text::encode/prometheus (prometheus 0.0.4): 10 metrics * 100 times
                        time:   [557.03 µs 563.12 µs 572.60 µs]
text::encode/prometheus_client (openmetrics 0.0.1): 10 metrics * 100 times
                        time:   [305.53 µs 308.26 µs 312.16 µs]
text::encode/fastmetrics (prometheus 0.0.4): 10 metrics * 100 times
                        time:   [112.74 µs 113.77 µs 114.92 µs]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 10 metrics * 100 times
                        time:   [113.23 µs 114.25 µs 115.69 µs]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 10 metrics * 100 times
                        time:   [110.99 µs 111.90 µs 112.81 µs]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 10 metrics * 100 times
                        time:   [128.44 µs 131.12 µs 135.63 µs]
text::encode/fastmetrics (openmetrics 0.0.1): 10 metrics * 100 times
                        time:   [114.05 µs 114.80 µs 115.54 µs]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 10 metrics * 100 times
                        time:   [113.32 µs 114.28 µs 115.42 µs]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 10 metrics * 100 times
                        time:   [111.11 µs 112.16 µs 113.13 µs]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 10 metrics * 100 times
                        time:   [131.93 µs 133.65 µs 135.29 µs]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 10 metrics * 1000 times
                        time:   [8.3331 ms 8.4597 ms 8.6706 ms]
text::encode/measured (prometheus 0.0.4): 10 metrics * 1000 times
                        time:   [216.34 µs 217.18 µs 218.15 µs]
text::encode/prometheus (prometheus 0.0.4): 10 metrics * 1000 times
                        time:   [614.43 µs 620.41 µs 627.65 µs]
text::encode/prometheus_client (openmetrics 0.0.1): 10 metrics * 1000 times
                        time:   [329.71 µs 331.27 µs 333.19 µs]
text::encode/fastmetrics (prometheus 0.0.4): 10 metrics * 1000 times
                        time:   [122.75 µs 123.27 µs 123.91 µs]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 10 metrics * 1000 times
                        time:   [123.41 µs 125.14 µs 127.20 µs]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 10 metrics * 1000 times
                        time:   [120.30 µs 120.87 µs 121.53 µs]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 10 metrics * 1000 times
                        time:   [138.71 µs 139.82 µs 141.64 µs]
text::encode/fastmetrics (openmetrics 0.0.1): 10 metrics * 1000 times
                        time:   [123.18 µs 124.40 µs 126.23 µs]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 10 metrics * 1000 times
                        time:   [122.64 µs 123.12 µs 123.67 µs]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 10 metrics * 1000 times
                        time:   [120.58 µs 121.04 µs 121.63 µs]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 10 metrics * 1000 times
                        time:   [142.67 µs 144.27 µs 146.91 µs]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 10 metrics * 10000 times
                        time:   [9.3668 ms 9.5188 ms 9.6621 ms]
text::encode/measured (prometheus 0.0.4): 10 metrics * 10000 times
                        time:   [218.80 µs 219.96 µs 221.34 µs]
text::encode/prometheus (prometheus 0.0.4): 10 metrics * 10000 times
                        time:   [624.28 µs 626.72 µs 629.49 µs]
text::encode/prometheus_client (openmetrics 0.0.1): 10 metrics * 10000 times
                        time:   [333.22 µs 334.94 µs 336.93 µs]
text::encode/fastmetrics (prometheus 0.0.4): 10 metrics * 10000 times
                        time:   [123.14 µs 123.80 µs 124.61 µs]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 10 metrics * 10000 times
                        time:   [123.98 µs 125.84 µs 129.12 µs]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 10 metrics * 10000 times
                        time:   [120.33 µs 121.24 µs 122.26 µs]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 10 metrics * 10000 times
                        time:   [139.13 µs 140.05 µs 141.49 µs]
text::encode/fastmetrics (openmetrics 0.0.1): 10 metrics * 10000 times
                        time:   [123.12 µs 123.69 µs 124.33 µs]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 10 metrics * 10000 times
                        time:   [124.17 µs 124.59 µs 125.04 µs]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 10 metrics * 10000 times
                        time:   [121.08 µs 122.20 µs 123.73 µs]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 10 metrics * 10000 times
                        time:   [144.82 µs 145.60 µs 146.47 µs]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 10 metrics * 100000 times
                        time:   [9.7409 ms 9.8577 ms 9.9615 ms]
text::encode/measured (prometheus 0.0.4): 10 metrics * 100000 times
                        time:   [219.23 µs 222.81 µs 228.50 µs]
text::encode/prometheus (prometheus 0.0.4): 10 metrics * 100000 times
                        time:   [672.58 µs 690.73 µs 718.56 µs]
text::encode/prometheus_client (openmetrics 0.0.1): 10 metrics * 100000 times
                        time:   [334.73 µs 337.46 µs 340.52 µs]
text::encode/fastmetrics (prometheus 0.0.4): 10 metrics * 100000 times
                        time:   [127.27 µs 129.13 µs 132.08 µs]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 10 metrics * 100000 times
                        time:   [125.85 µs 126.36 µs 126.96 µs]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 10 metrics * 100000 times
                        time:   [124.58 µs 127.97 µs 132.94 µs]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 10 metrics * 100000 times
                        time:   [141.73 µs 142.56 µs 143.53 µs]
text::encode/fastmetrics (openmetrics 0.0.1): 10 metrics * 100000 times
                        time:   [126.57 µs 127.12 µs 127.69 µs]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 10 metrics * 100000 times
                        time:   [126.86 µs 127.66 µs 128.60 µs]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 10 metrics * 100000 times
                        time:   [125.11 µs 125.68 µs 126.28 µs]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 10 metrics * 100000 times
                        time:   [147.04 µs 147.96 µs 149.39 µs]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 100 metrics * 100 times
                        time:   [38.111 ms 38.864 ms 39.721 ms]
text::encode/measured (prometheus 0.0.4): 100 metrics * 100 times
                        time:   [2.0733 ms 2.0837 ms 2.0953 ms]
text::encode/prometheus (prometheus 0.0.4): 100 metrics * 100 times
                        time:   [5.9244 ms 5.9498 ms 5.9759 ms]
text::encode/prometheus_client (openmetrics 0.0.1): 100 metrics * 100 times
                        time:   [3.0895 ms 3.1055 ms 3.1255 ms]
text::encode/fastmetrics (prometheus 0.0.4): 100 metrics * 100 times
                        time:   [1.2002 ms 1.2099 ms 1.2236 ms]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 100 metrics * 100 times
                        time:   [1.1932 ms 1.2030 ms 1.2148 ms]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 100 metrics * 100 times
                        time:   [1.1678 ms 1.1772 ms 1.1901 ms]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 100 metrics * 100 times
                        time:   [1.3633 ms 1.3767 ms 1.3938 ms]
text::encode/fastmetrics (openmetrics 0.0.1): 100 metrics * 100 times
                        time:   [1.2005 ms 1.2063 ms 1.2124 ms]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 100 metrics * 100 times
                        time:   [1.2157 ms 1.2294 ms 1.2455 ms]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 100 metrics * 100 times
                        time:   [1.1879 ms 1.2329 ms 1.2916 ms]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 100 metrics * 100 times
                        time:   [1.4318 ms 1.4594 ms 1.4843 ms]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 100 metrics * 1000 times
                        time:   [84.278 ms 85.181 ms 86.294 ms]
text::encode/measured (prometheus 0.0.4): 100 metrics * 1000 times
                        time:   [2.2076 ms 2.2163 ms 2.2263 ms]
text::encode/prometheus (prometheus 0.0.4): 100 metrics * 1000 times
                        time:   [6.4466 ms 6.5866 ms 6.8368 ms]
text::encode/prometheus_client (openmetrics 0.0.1): 100 metrics * 1000 times
                        time:   [3.3536 ms 3.3888 ms 3.4405 ms]
text::encode/fastmetrics (prometheus 0.0.4): 100 metrics * 1000 times
                        time:   [1.2976 ms 1.3066 ms 1.3167 ms]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 100 metrics * 1000 times
                        time:   [1.2911 ms 1.3040 ms 1.3239 ms]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 100 metrics * 1000 times
                        time:   [1.2907 ms 1.3178 ms 1.3571 ms]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 100 metrics * 1000 times
                        time:   [1.4636 ms 1.4784 ms 1.4941 ms]
text::encode/fastmetrics (openmetrics 0.0.1): 100 metrics * 1000 times
                        time:   [1.3034 ms 1.3144 ms 1.3259 ms]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 100 metrics * 1000 times
                        time:   [1.2924 ms 1.2970 ms 1.3025 ms]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 100 metrics * 1000 times
                        time:   [1.2728 ms 1.2965 ms 1.3368 ms]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 100 metrics * 1000 times
                        time:   [1.5159 ms 1.5217 ms 1.5274 ms]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 100 metrics * 10000 times
                        time:   [97.397 ms 98.186 ms 98.993 ms]
text::encode/measured (prometheus 0.0.4): 100 metrics * 10000 times
                        time:   [2.2384 ms 2.2475 ms 2.2580 ms]
text::encode/prometheus (prometheus 0.0.4): 100 metrics * 10000 times
                        time:   [6.6125 ms 6.6539 ms 6.6985 ms]
text::encode/prometheus_client (openmetrics 0.0.1): 100 metrics * 10000 times
                        time:   [3.3911 ms 3.4438 ms 3.5354 ms]
text::encode/fastmetrics (prometheus 0.0.4): 100 metrics * 10000 times
                        time:   [1.2869 ms 1.2912 ms 1.2957 ms]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 100 metrics * 10000 times
                        time:   [1.2851 ms 1.2902 ms 1.2967 ms]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 100 metrics * 10000 times
                        time:   [1.2654 ms 1.2766 ms 1.2897 ms]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 100 metrics * 10000 times
                        time:   [1.5019 ms 1.5801 ms 1.6786 ms]
text::encode/fastmetrics (openmetrics 0.0.1): 100 metrics * 10000 times
                        time:   [1.3013 ms 1.3169 ms 1.3434 ms]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 100 metrics * 10000 times
                        time:   [1.3088 ms 1.3286 ms 1.3598 ms]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 100 metrics * 10000 times
                        time:   [1.2713 ms 1.2975 ms 1.3416 ms]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 100 metrics * 10000 times
                        time:   [1.4998 ms 1.5110 ms 1.5273 ms]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 100 metrics * 100000 times
                        time:   [107.78 ms 109.42 ms 111.23 ms]
text::encode/measured (prometheus 0.0.4): 100 metrics * 100000 times
                        time:   [2.2235 ms 2.2828 ms 2.3894 ms]
text::encode/prometheus (prometheus 0.0.4): 100 metrics * 100000 times
                        time:   [6.8546 ms 6.9062 ms 6.9684 ms]
text::encode/prometheus_client (openmetrics 0.0.1): 100 metrics * 100000 times
                        time:   [3.3720 ms 3.4012 ms 3.4373 ms]
text::encode/fastmetrics (prometheus 0.0.4): 100 metrics * 100000 times
                        time:   [1.3091 ms 1.3171 ms 1.3269 ms]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 100 metrics * 100000 times
                        time:   [1.3197 ms 1.3492 ms 1.4054 ms]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 100 metrics * 100000 times
                        time:   [1.2864 ms 1.2952 ms 1.3072 ms]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 100 metrics * 100000 times
                        time:   [1.4906 ms 1.5225 ms 1.5751 ms]
text::encode/fastmetrics (openmetrics 0.0.1): 100 metrics * 100000 times
                        time:   [1.3261 ms 1.3330 ms 1.3411 ms]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 100 metrics * 100000 times
                        time:   [1.3195 ms 1.3254 ms 1.3311 ms]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 100 metrics * 100000 times
                        time:   [1.2897 ms 1.3188 ms 1.3690 ms]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 100 metrics * 100000 times
                        time:   [1.5290 ms 1.5408 ms 1.5542 ms]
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
cargo bench --bench protobuf  -- --quiet
# Or `just bench protobuf`
```

Each group of metrics includes a counter (u64) and a histogram.

```text
protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 10 metrics * 100 times
                        time:   [2.7898 ms 2.9457 ms 3.1185 ms]
protobuf::encode/measured (self/prometheus): 10 metrics * 100 times
                        time:   [49.347 µs 50.863 µs 52.698 µs]
protobuf::encode/prometheus (protobuf/prometheus): 10 metrics * 100 times
                        time:   [169.89 µs 172.47 µs 175.33 µs]
protobuf::encode/prometheus_client (prost/prometheus): 10 metrics * 100 times
                        time:   [249.80 µs 260.04 µs 272.10 µs]
protobuf::encode/fastmetrics (self/prometheus): 10 metrics * 100 times
                        time:   [36.847 µs 37.097 µs 37.363 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 10 metrics * 1000 times
                        time:   [8.2785 ms 8.4432 ms 8.6365 ms]
protobuf::encode/measured (self/prometheus): 10 metrics * 1000 times
                        time:   [51.522 µs 51.905 µs 52.373 µs]
protobuf::encode/prometheus (protobuf/prometheus): 10 metrics * 1000 times
                        time:   [184.46 µs 189.78 µs 197.60 µs]
protobuf::encode/prometheus_client (prost/prometheus): 10 metrics * 1000 times
                        time:   [251.03 µs 253.22 µs 255.76 µs]
protobuf::encode/fastmetrics (self/prometheus): 10 metrics * 1000 times
                        time:   [39.609 µs 39.892 µs 40.356 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 10 metrics * 10000 times
                        time:   [9.5146 ms 9.8860 ms 10.192 ms]
protobuf::encode/measured (self/prometheus): 10 metrics * 10000 times
                        time:   [51.590 µs 51.776 µs 51.993 µs]
protobuf::encode/prometheus (protobuf/prometheus): 10 metrics * 10000 times
                        time:   [183.54 µs 185.55 µs 187.99 µs]
protobuf::encode/prometheus_client (prost/prometheus): 10 metrics * 10000 times
                        time:   [259.08 µs 263.48 µs 268.87 µs]
protobuf::encode/fastmetrics (self/prometheus): 10 metrics * 10000 times
                        time:   [39.797 µs 39.936 µs 40.104 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 10 metrics * 100000 times
                        time:   [10.013 ms 10.240 ms 10.567 ms]
protobuf::encode/measured (self/prometheus): 10 metrics * 100000 times
                        time:   [51.588 µs 52.074 µs 52.982 µs]
protobuf::encode/prometheus (protobuf/prometheus): 10 metrics * 100000 times
                        time:   [182.15 µs 182.94 µs 183.82 µs]
protobuf::encode/prometheus_client (prost/prometheus): 10 metrics * 100000 times
                        time:   [260.68 µs 262.67 µs 264.87 µs]
protobuf::encode/fastmetrics (self/prometheus): 10 metrics * 100000 times
                        time:   [40.814 µs 41.023 µs 41.276 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 100 metrics * 100 times
                        time:   [31.516 ms 32.423 ms 33.406 ms]
protobuf::encode/measured (self/prometheus): 100 metrics * 100 times
                        time:   [489.04 µs 491.47 µs 494.07 µs]
protobuf::encode/prometheus (protobuf/prometheus): 100 metrics * 100 times
                        time:   [1.8484 ms 1.8662 ms 1.8935 ms]
protobuf::encode/prometheus_client (prost/prometheus): 100 metrics * 100 times
                        time:   [2.6046 ms 2.6219 ms 2.6402 ms]
protobuf::encode/fastmetrics (self/prometheus): 100 metrics * 100 times
                        time:   [358.20 µs 361.15 µs 364.84 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 100 metrics * 1000 times
                        time:   [84.480 ms 84.884 ms 85.314 ms]
protobuf::encode/measured (self/prometheus): 100 metrics * 1000 times
                        time:   [521.77 µs 523.53 µs 525.55 µs]
protobuf::encode/prometheus (protobuf/prometheus): 100 metrics * 1000 times
                        time:   [2.0016 ms 2.0259 ms 2.0578 ms]
protobuf::encode/prometheus_client (prost/prometheus): 100 metrics * 1000 times
                        time:   [2.7701 ms 2.7981 ms 2.8319 ms]
protobuf::encode/fastmetrics (self/prometheus): 100 metrics * 1000 times
                        time:   [384.60 µs 388.48 µs 393.27 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 100 metrics * 10000 times
                        time:   [98.133 ms 99.023 ms 99.769 ms]
protobuf::encode/measured (self/prometheus): 100 metrics * 10000 times
                        time:   [524.27 µs 526.42 µs 528.93 µs]
protobuf::encode/prometheus (protobuf/prometheus): 100 metrics * 10000 times
                        time:   [2.0247 ms 2.0442 ms 2.0656 ms]
protobuf::encode/prometheus_client (prost/prometheus): 100 metrics * 10000 times
                        time:   [2.8433 ms 2.8724 ms 2.9140 ms]
protobuf::encode/fastmetrics (self/prometheus): 100 metrics * 10000 times
                        time:   [384.41 µs 386.29 µs 388.59 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 100 metrics * 100000 times
                        time:   [105.82 ms 106.58 ms 108.09 ms]
protobuf::encode/measured (self/prometheus): 100 metrics * 100000 times
                        time:   [526.25 µs 529.02 µs 532.12 µs]
protobuf::encode/prometheus (protobuf/prometheus): 100 metrics * 100000 times
                        time:   [2.0213 ms 2.0420 ms 2.0683 ms]
protobuf::encode/prometheus_client (prost/prometheus): 100 metrics * 100000 times
                        time:   [2.9113 ms 2.9436 ms 2.9842 ms]
protobuf::encode/fastmetrics (self/prometheus): 100 metrics * 100000 times
                        time:   [394.00 µs 398.19 µs 404.22 µs]
```
