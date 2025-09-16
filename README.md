# Rust Network Framework Latency Evaluation

This test is adapted from this [blog](https://zenoh.io/blog/2022-04-14-rust-async-eval/).
It compares the latency of `std`, `async-std`, `tokio`, and `smol`.

## How to run

1. Build the binary
```console
cargo build --release
```
2. Run the test script (requires [Nushell](https://www.nushell.sh/) to be installed).
```console
./run.sh
```
3. Plot the result (requires pandas and plotly to be installed)
```console
./plot.py -d _results_netbench_test/
```
4. Open _\_img/rtt_comparison.html_

## Example Result

- Spec
    - OS: NixOS 25.11.20250905.8eb28ad (Xantusia) x86_64
    - CPU: AMD Ryzen 7 7840U w/ Radeon 780M Graphics (16) @ 5.132GHz

![comparison](./asset/comparison.png)

### P50 (Median) RTT values for 64 bytes payload (μs)

| rate_label   |   async-std |   smol |    std |   tokio |
|:-------------|------------:|-------:|-------:|--------:|
| 10 Hz        |      340.75 | 317.84 | 229.98 |  296.08 |
| 100 Hz       |      239.11 | 243.60 | 238.42 |  265.34 |
| 1 KHz        |       31.42 |  31.14 |  25.43 |  112.44 |
| 10 KHz       |       22.30 |  23.77 |  23.37 |   36.18 |
| Inf Hz       |       14.43 |  14.33 |  11.00 |   35.31 |
