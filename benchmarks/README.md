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
                        time:   [3.5254 ms 3.7638 ms 4.0381 ms]
text::encode/measured (prometheus 0.0.4): 10 metrics * 100 times
                        time:   [210.97 µs 217.72 µs 228.11 µs]
text::encode/prometheus (prometheus 0.0.4): 10 metrics * 100 times
                        time:   [571.47 µs 589.17 µs 614.41 µs]
text::encode/prometheus_client (openmetrics 0.0.1): 10 metrics * 100 times
                        time:   [309.26 µs 311.41 µs 313.66 µs]
text::encode/fastmetrics (prometheus 0.0.4): 10 metrics * 100 times
                        time:   [189.52 µs 192.58 µs 196.10 µs]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 10 metrics * 100 times
                        time:   [190.93 µs 193.79 µs 197.12 µs]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 10 metrics * 100 times
                        time:   [176.23 µs 178.45 µs 180.91 µs]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 10 metrics * 100 times
                        time:   [301.42 µs 313.95 µs 334.90 µs]
text::encode/fastmetrics (openmetrics 0.0.1): 10 metrics * 100 times
                        time:   [186.99 µs 199.59 µs 217.87 µs]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 10 metrics * 100 times
                        time:   [193.36 µs 226.94 µs 291.32 µs]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 10 metrics * 100 times
                        time:   [191.21 µs 204.97 µs 221.74 µs]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 10 metrics * 100 times
                        time:   [310.59 µs 317.42 µs 324.82 µs]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 10 metrics * 1000 times
                        time:   [8.3737 ms 8.5896 ms 8.8441 ms]
text::encode/measured (prometheus 0.0.4): 10 metrics * 1000 times
                        time:   [222.83 µs 224.85 µs 227.32 µs]
text::encode/prometheus (prometheus 0.0.4): 10 metrics * 1000 times
                        time:   [628.12 µs 635.15 µs 643.26 µs]
text::encode/prometheus_client (openmetrics 0.0.1): 10 metrics * 1000 times
                        time:   [342.82 µs 357.05 µs 375.16 µs]
text::encode/fastmetrics (prometheus 0.0.4): 10 metrics * 1000 times
                        time:   [198.36 µs 206.54 µs 218.70 µs]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 10 metrics * 1000 times
                        time:   [201.32 µs 220.82 µs 248.23 µs]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 10 metrics * 1000 times
                        time:   [187.40 µs 189.90 µs 192.52 µs]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 10 metrics * 1000 times
                        time:   [337.70 µs 350.47 µs 367.23 µs]
text::encode/fastmetrics (openmetrics 0.0.1): 10 metrics * 1000 times
                        time:   [201.62 µs 203.88 µs 206.44 µs]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 10 metrics * 1000 times
                        time:   [204.21 µs 217.58 µs 234.77 µs]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 10 metrics * 1000 times
                        time:   [190.77 µs 193.72 µs 198.24 µs]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 10 metrics * 1000 times
                        time:   [319.89 µs 329.52 µs 342.98 µs]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 10 metrics * 10000 times
                        time:   [9.2399 ms 9.4363 ms 9.6163 ms]
text::encode/measured (prometheus 0.0.4): 10 metrics * 10000 times
                        time:   [220.82 µs 222.15 µs 223.69 µs]
text::encode/prometheus (prometheus 0.0.4): 10 metrics * 10000 times
                        time:   [621.55 µs 626.37 µs 632.11 µs]
text::encode/prometheus_client (openmetrics 0.0.1): 10 metrics * 10000 times
                        time:   [332.51 µs 335.27 µs 338.74 µs]
text::encode/fastmetrics (prometheus 0.0.4): 10 metrics * 10000 times
                        time:   [194.58 µs 195.98 µs 197.70 µs]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 10 metrics * 10000 times
                        time:   [197.11 µs 199.29 µs 201.86 µs]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 10 metrics * 10000 times
                        time:   [186.30 µs 187.76 µs 189.80 µs]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 10 metrics * 10000 times
                        time:   [314.24 µs 316.07 µs 318.29 µs]
text::encode/fastmetrics (openmetrics 0.0.1): 10 metrics * 10000 times
                        time:   [199.49 µs 201.05 µs 202.81 µs]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 10 metrics * 10000 times
                        time:   [200.82 µs 205.62 µs 212.68 µs]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 10 metrics * 10000 times
                        time:   [193.77 µs 204.72 µs 219.21 µs]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 10 metrics * 10000 times
                        time:   [315.32 µs 316.75 µs 318.38 µs]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 10 metrics * 100000 times
                        time:   [9.7215 ms 9.8955 ms 10.072 ms]
text::encode/measured (prometheus 0.0.4): 10 metrics * 100000 times
                        time:   [216.22 µs 216.79 µs 217.45 µs]
text::encode/prometheus (prometheus 0.0.4): 10 metrics * 100000 times
                        time:   [649.38 µs 654.03 µs 659.45 µs]
text::encode/prometheus_client (openmetrics 0.0.1): 10 metrics * 100000 times
                        time:   [340.30 µs 352.79 µs 368.54 µs]
text::encode/fastmetrics (prometheus 0.0.4): 10 metrics * 100000 times
                        time:   [196.74 µs 198.39 µs 200.62 µs]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 10 metrics * 100000 times
                        time:   [197.79 µs 199.77 µs 202.47 µs]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 10 metrics * 100000 times
                        time:   [190.43 µs 191.55 µs 192.77 µs]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 10 metrics * 100000 times
                        time:   [317.66 µs 320.87 µs 325.02 µs]
text::encode/fastmetrics (openmetrics 0.0.1): 10 metrics * 100000 times
                        time:   [203.32 µs 206.44 µs 209.73 µs]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 10 metrics * 100000 times
                        time:   [201.19 µs 202.53 µs 204.05 µs]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 10 metrics * 100000 times
                        time:   [196.72 µs 200.98 µs 206.52 µs]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 10 metrics * 100000 times
                        time:   [320.40 µs 325.27 µs 331.97 µs]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 100 metrics * 100 times
                        time:   [39.657 ms 41.512 ms 44.426 ms]
text::encode/measured (prometheus 0.0.4): 100 metrics * 100 times
                        time:   [2.1261 ms 2.1715 ms 2.2288 ms]
text::encode/prometheus (prometheus 0.0.4): 100 metrics * 100 times
                        time:   [6.0765 ms 6.1496 ms 6.2293 ms]
text::encode/prometheus_client (openmetrics 0.0.1): 100 metrics * 100 times
                        time:   [3.1913 ms 3.3218 ms 3.5030 ms]
text::encode/fastmetrics (prometheus 0.0.4): 100 metrics * 100 times
                        time:   [1.8509 ms 1.8690 ms 1.8905 ms]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 100 metrics * 100 times
                        time:   [1.9367 ms 2.1599 ms 2.4857 ms]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 100 metrics * 100 times
                        time:   [1.8476 ms 1.9035 ms 1.9619 ms]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 100 metrics * 100 times
                        time:   [3.4592 ms 4.1517 ms 4.8928 ms]
text::encode/fastmetrics (openmetrics 0.0.1): 100 metrics * 100 times
                        time:   [1.9561 ms 2.0201 ms 2.0921 ms]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 100 metrics * 100 times
                        time:   [1.8927 ms 1.9152 ms 1.9421 ms]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 100 metrics * 100 times
                        time:   [1.8132 ms 1.8309 ms 1.8559 ms]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 100 metrics * 100 times
                        time:   [3.0047 ms 3.1368 ms 3.3991 ms]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 100 metrics * 1000 times
                        time:   [84.067 ms 85.561 ms 87.204 ms]
text::encode/measured (prometheus 0.0.4): 100 metrics * 1000 times
                        time:   [2.2310 ms 2.2508 ms 2.2782 ms]
text::encode/prometheus (prometheus 0.0.4): 100 metrics * 1000 times
                        time:   [6.3827 ms 6.6114 ms 7.0172 ms]
text::encode/prometheus_client (openmetrics 0.0.1): 100 metrics * 1000 times
                        time:   [3.3210 ms 3.3416 ms 3.3667 ms]
text::encode/fastmetrics (prometheus 0.0.4): 100 metrics * 1000 times
                        time:   [1.9813 ms 2.0758 ms 2.2662 ms]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 100 metrics * 1000 times
                        time:   [2.0159 ms 2.0335 ms 2.0563 ms]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 100 metrics * 1000 times
                        time:   [1.9577 ms 2.0040 ms 2.0578 ms]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 100 metrics * 1000 times
                        time:   [3.2028 ms 3.2171 ms 3.2324 ms]
text::encode/fastmetrics (openmetrics 0.0.1): 100 metrics * 1000 times
                        time:   [2.0586 ms 2.0800 ms 2.1070 ms]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 100 metrics * 1000 times
                        time:   [2.0033 ms 2.0147 ms 2.0298 ms]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 100 metrics * 1000 times
                        time:   [1.9552 ms 2.0013 ms 2.0715 ms]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 100 metrics * 1000 times
                        time:   [3.2321 ms 3.2683 ms 3.3058 ms]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 100 metrics * 10000 times
                        time:   [97.875 ms 101.25 ms 105.68 ms]
text::encode/measured (prometheus 0.0.4): 100 metrics * 10000 times
                        time:   [2.2638 ms 2.2802 ms 2.2985 ms]
text::encode/prometheus (prometheus 0.0.4): 100 metrics * 10000 times
                        time:   [6.8675 ms 7.0251 ms 7.2153 ms]
text::encode/prometheus_client (openmetrics 0.0.1): 100 metrics * 10000 times
                        time:   [3.4849 ms 3.5539 ms 3.6422 ms]
text::encode/fastmetrics (prometheus 0.0.4): 100 metrics * 10000 times
                        time:   [2.0706 ms 2.1103 ms 2.1529 ms]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 100 metrics * 10000 times
                        time:   [2.0438 ms 2.0592 ms 2.0777 ms]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 100 metrics * 10000 times
                        time:   [1.9628 ms 1.9829 ms 2.0121 ms]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 100 metrics * 10000 times
                        time:   [3.2864 ms 3.3324 ms 3.3918 ms]
text::encode/fastmetrics (openmetrics 0.0.1): 100 metrics * 10000 times
                        time:   [2.0681 ms 2.1021 ms 2.1519 ms]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 100 metrics * 10000 times
                        time:   [2.1676 ms 2.2307 ms 2.3093 ms]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 100 metrics * 10000 times
                        time:   [1.9711 ms 1.9964 ms 2.0223 ms]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 100 metrics * 10000 times
                        time:   [3.2559 ms 3.2834 ms 3.3166 ms]

text::encode/metrics_exporter_prometheus (prometheus 0.0.4): 100 metrics * 100000 times
                        time:   [107.74 ms 109.35 ms 111.02 ms]
text::encode/measured (prometheus 0.0.4): 100 metrics * 100000 times
                        time:   [2.2162 ms 2.2255 ms 2.2361 ms]
text::encode/prometheus (prometheus 0.0.4): 100 metrics * 100000 times
                        time:   [6.7918 ms 6.8506 ms 6.9221 ms]
text::encode/prometheus_client (openmetrics 0.0.1): 100 metrics * 100000 times
                        time:   [3.3975 ms 3.4649 ms 3.5601 ms]
text::encode/fastmetrics (prometheus 0.0.4): 100 metrics * 100000 times
                        time:   [2.0658 ms 2.1076 ms 2.1574 ms]
text::encode/fastmetrics (prometheus 1.0.0, legacy + underscores): 100 metrics * 100000 times
                        time:   [2.0866 ms 2.1549 ms 2.2365 ms]
text::encode/fastmetrics (prometheus 1.0.0, allow utf8): 100 metrics * 100000 times
                        time:   [1.9460 ms 1.9699 ms 2.0022 ms]
text::encode/fastmetrics (prometheus 1.0.0, utf8 + underscores): 100 metrics * 100000 times
                        time:   [3.2144 ms 3.4183 ms 3.8892 ms]
text::encode/fastmetrics (openmetrics 0.0.1): 100 metrics * 100000 times
                        time:   [2.0595 ms 2.0794 ms 2.1038 ms]
text::encode/fastmetrics (openmetrics 1.0.0, legacy + underscores): 100 metrics * 100000 times
                        time:   [2.0333 ms 2.0389 ms 2.0454 ms]
text::encode/fastmetrics (openmetrics 1.0.0, allow utf8): 100 metrics * 100000 times
                        time:   [1.9632 ms 1.9792 ms 1.9980 ms]
text::encode/fastmetrics (openmetrics 1.0.0, utf8 + underscores): 100 metrics * 100000 times
                        time:   [3.2195 ms 3.2432 ms 3.2749 ms]
```

## Protobuf Encoding

- metrics-exporter-prometheus: use the [prost] crate for (prometheus) protobuf encoding
- measured: use [measured-prometheus-protobuf] for (prometheus) protobuf encoding
- prometheus: use the [protobuf] crate for (prometheus) protobuf encoding
- prometheus-client: use the [prost] crate for (prometheus) protobuf encoding
- fastmetrics: use the [prost] crate for (prometheus) protobuf encoding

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
                        time:   [3.1256 ms 3.2799 ms 3.4163 ms]
protobuf::encode/measured (self/prometheus): 10 metrics * 100 times
                        time:   [48.416 µs 51.088 µs 55.838 µs]
protobuf::encode/prometheus (protobuf/prometheus): 10 metrics * 100 times
                        time:   [167.71 µs 169.22 µs 170.76 µs]
protobuf::encode/prometheus_client (prost/prometheus): 10 metrics * 100 times
                        time:   [235.85 µs 237.67 µs 239.75 µs]
protobuf::encode/fastmetrics (prost/prometheus): 10 metrics * 100 times
                        time:   [69.142 µs 72.880 µs 78.347 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 10 metrics * 1000 times
                        time:   [8.7970 ms 9.0251 ms 9.3368 ms]
protobuf::encode/measured (self/prometheus): 10 metrics * 1000 times
                        time:   [52.844 µs 57.832 µs 67.078 µs]
protobuf::encode/prometheus (protobuf/prometheus): 10 metrics * 1000 times
                        time:   [189.72 µs 192.56 µs 195.87 µs]
protobuf::encode/prometheus_client (prost/prometheus): 10 metrics * 1000 times
                        time:   [258.33 µs 260.77 µs 263.86 µs]
protobuf::encode/fastmetrics (prost/prometheus): 10 metrics * 1000 times
                        time:   [69.716 µs 70.171 µs 70.651 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 10 metrics * 10000 times
                        time:   [9.5296 ms 9.6935 ms 10.043 ms]
protobuf::encode/measured (self/prometheus): 10 metrics * 10000 times
                        time:   [51.452 µs 51.783 µs 52.196 µs]
protobuf::encode/prometheus (protobuf/prometheus): 10 metrics * 10000 times
                        time:   [185.40 µs 195.33 µs 209.12 µs]
protobuf::encode/prometheus_client (prost/prometheus): 10 metrics * 10000 times
                        time:   [263.20 µs 268.57 µs 274.87 µs]
protobuf::encode/fastmetrics (prost/prometheus): 10 metrics * 10000 times
                        time:   [71.449 µs 72.460 µs 73.563 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 10 metrics * 100000 times
                        time:   [10.024 ms 10.214 ms 10.480 ms]
protobuf::encode/measured (self/prometheus): 10 metrics * 100000 times
                        time:   [51.734 µs 53.513 µs 56.448 µs]
protobuf::encode/prometheus (protobuf/prometheus): 10 metrics * 100000 times
                        time:   [182.82 µs 184.19 µs 185.51 µs]
protobuf::encode/prometheus_client (prost/prometheus): 10 metrics * 100000 times
                        time:   [260.54 µs 263.43 µs 267.13 µs]
protobuf::encode/fastmetrics (prost/prometheus): 10 metrics * 100000 times
                        time:   [71.123 µs 78.481 µs 89.363 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 100 metrics * 100 times
                        time:   [32.732 ms 33.429 ms 34.043 ms]
protobuf::encode/measured (self/prometheus): 100 metrics * 100 times
                        time:   [490.65 µs 502.76 µs 524.08 µs]
protobuf::encode/prometheus (protobuf/prometheus): 100 metrics * 100 times
                        time:   [1.8819 ms 1.9075 ms 1.9333 ms]
protobuf::encode/prometheus_client (prost/prometheus): 100 metrics * 100 times
                        time:   [2.5404 ms 2.5705 ms 2.6122 ms]
protobuf::encode/fastmetrics (prost/prometheus): 100 metrics * 100 times
                        time:   [629.03 µs 631.88 µs 634.94 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 100 metrics * 1000 times
                        time:   [85.048 ms 85.395 ms 85.941 ms]
protobuf::encode/measured (self/prometheus): 100 metrics * 1000 times
                        time:   [519.36 µs 523.48 µs 530.15 µs]
protobuf::encode/prometheus (protobuf/prometheus): 100 metrics * 1000 times
                        time:   [2.0087 ms 2.0266 ms 2.0461 ms]
protobuf::encode/prometheus_client (prost/prometheus): 100 metrics * 1000 times
                        time:   [2.7410 ms 2.7626 ms 2.7870 ms]
protobuf::encode/fastmetrics (prost/prometheus): 100 metrics * 1000 times
                        time:   [678.21 µs 685.98 µs 696.64 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 100 metrics * 10000 times
                        time:   [97.758 ms 101.59 ms 108.70 ms]
protobuf::encode/measured (self/prometheus): 100 metrics * 10000 times
                        time:   [518.62 µs 520.83 µs 523.30 µs]
protobuf::encode/prometheus (protobuf/prometheus): 100 metrics * 10000 times
                        time:   [1.9861 ms 2.0069 ms 2.0316 ms]
protobuf::encode/prometheus_client (prost/prometheus): 100 metrics * 10000 times
                        time:   [2.7768 ms 2.7935 ms 2.8132 ms]
protobuf::encode/fastmetrics (prost/prometheus): 100 metrics * 10000 times
                        time:   [673.97 µs 676.97 µs 680.44 µs]

protobuf::encode/metrics_exporter_prometheus (prost/prometheus): 100 metrics * 100000 times
                        time:   [107.02 ms 109.40 ms 113.25 ms]
protobuf::encode/measured (self/prometheus): 100 metrics * 100000 times
                        time:   [525.66 µs 530.39 µs 536.31 µs]
protobuf::encode/prometheus (protobuf/prometheus): 100 metrics * 100000 times
                        time:   [2.0562 ms 2.0899 ms 2.1314 ms]
protobuf::encode/prometheus_client (prost/prometheus): 100 metrics * 100000 times
                        time:   [2.8434 ms 2.8825 ms 2.9280 ms]
protobuf::encode/fastmetrics (prost/prometheus): 100 metrics * 100000 times
                        time:   [679.88 µs 692.30 µs 710.77 µs]
```
