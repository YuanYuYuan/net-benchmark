# Rust Network Framework Latency Evaluation

This test is adapted from this [blog](https://zenoh.io/blog/2022-04-14-rust-async-eval/) and served as the supplemenetary material to this post [Day 12: Zenoh 的 非同步 Runtime 抉擇之路 ](https://ithelp.ithome.com.tw/articles/10381523).
It compares the latency of `std`, `async-std`, `tokio`, and `smol` across both TCP and UDP protocols.


## How to run

1. Build the binary
```console
cargo build --release
```
2. Run the test script (requires [Nushell](https://www.nushell.sh/) to be installed).
```console
./run.nu
```
3. Parse results to CSV and markdown format
```console
nu stat.nu
```
4. Plot the result (requires pandas and plotly to be installed)
```console
python3 plot.py -f _result.csv
```
5. Open _\_rtt_comparison.html_

## Output

The test generates:
- `_result.csv`: Aggregated latency percentiles (p01, p05, p50, p95, p99) for all backend/protocol/interval combinations
- `_rtt_comparison.html`: Interactive visualization with 6 subplots showing [TCP, UDP] × [P05, P50, P95] percentiles

The visualization displays latency comparisons across different request rates (Max Rate, 10 KHz, 1 KHz, 100 Hz, 10 Hz) with logarithmic y-axis scaling for better visualization of the wide latency ranges.

## Example Result


![comparison](./asset/comparison.png)

- RTT Comparison in microseconds


| backend   | protocol | interval | payload | p01    | p05    | p50    | p95    | p99     |
| --------- | -------- | -------- | ------- | ------ | ------ | ------ | ------ | ------- |
| async-std | tcp      | 0        | 64      | 17273  | 17513  | 19036  | 26049  | 29365   |
| smol      | tcp      | 0        | 64      | 13345  | 13465  | 14307  | 20408  | 23304   |
| std       | tcp      | 0        | 64      | 10500  | 10590  | 11061  | 15990  | 18445   |
| tokio     | tcp      | 0        | 64      | 32912  | 33974  | 36037  | 79460  | 128512  |
| async-std | tcp      | 0.0001   | 64      | 26931  | 27672  | 32852  | 38552  | 55334   |
| smol      | tcp      | 0.0001   | 64      | 21109  | 21200  | 23825  | 29575  | 53961   |
| std       | tcp      | 0.0001   | 64      | 17933  | 21090  | 23464  | 28563  | 70372   |
| tokio     | tcp      | 0.0001   | 64      | 33613  | 34485  | 37460  | 111990 | 166013  |
| async-std | tcp      | 0.001    | 64      | 31709  | 32491  | 43612  | 59021  | 85701   |
| smol      | tcp      | 0.001    | 64      | 29225  | 29666  | 31509  | 56817  | 114335  |
| std       | tcp      | 0.001    | 64      | 23324  | 24085  | 25738  | 89678  | 121789  |
| tokio     | tcp      | 0.001    | 64      | 36819  | 46618  | 223040 | 685730 | 1090943 |
| async-std | tcp      | 0.01     | 64      | 78788  | 119926 | 352714 | 567207 | 795356  |
| smol      | tcp      | 0.01     | 64      | 58300  | 108644 | 273064 | 471257 | 897468  |
| std       | tcp      | 0.01     | 64      | 67356  | 118053 | 253096 | 361319 | 560605  |
| tokio     | tcp      | 0.01     | 64      | 86953  | 189987 | 352703 | 480474 | 609035  |
| async-std | tcp      | 0.1      | 64      | 145093 | 266842 | 438926 | 858806 | 1055866 |
| smol      | tcp      | 0.1      | 64      | 173947 | 245733 | 437773 | 593857 | 722199  |
| std       | tcp      | 0.1      | 64      | 146185 | 166623 | 259699 | 401615 | 514238  |
| tokio     | tcp      | 0.1      | 64      | 183034 | 212910 | 379444 | 491324 | 599749  |
| async-std | udp      | 0        | 64      | 12713  | 12814  | 13575  | 19347  | 21561   |
| smol      | udp      | 0        | 64      | 12724  | 12844  | 13575  | 19397  | 22302   |
| std       | udp      | 0        | 64      | 9778   | 9868   | 10309  | 14918  | 17132   |
| tokio     | udp      | 0        | 64      | 39444  | 40957  | 43582  | 57067  | 77706   |
| async-std | udp      | 0.0001   | 64      | 20128  | 20198  | 24957  | 28554  | 56867   |
| smol      | udp      | 0.0001   | 64      | 20148  | 20228  | 24987  | 28323  | 50735   |
| std       | udp      | 0.0001   | 64      | 17754  | 20127  | 22071  | 26479  | 52899   |
| tokio     | udp      | 0.0001   | 64      | 40556  | 41418  | 44233  | 88807  | 130195  |
| async-std | udp      | 0.001    | 64      | 27401  | 27862  | 29956  | 54302  | 124565  |
| smol      | udp      | 0.001    | 64      | 27422  | 27762  | 29716  | 48962  | 111049  |
| std       | udp      | 0.001    | 64      | 21580  | 22342  | 23855  | 85952  | 113223  |
| tokio     | udp      | 0.001    | 64      | 43412  | 53641  | 174087 | 785447 | 1109657 |
| async-std | udp      | 0.01     | 64      | 55424  | 116940 | 270138 | 449004 | 725144  |
| smol      | udp      | 0.01     | 64      | 56807  | 116299 | 271801 | 439958 | 784476  |
| std       | udp      | 0.01     | 64      | 50766  | 93887  | 238649 | 343136 | 531200  |
| tokio     | udp      | 0.01     | 64      | 70934  | 185238 | 419188 | 580882 | 732788  |
| async-std | udp      | 0.1      | 64      | 170631 | 197040 | 344467 | 524677 | 777543  |
| smol      | udp      | 0.1      | 64      | 148289 | 189937 | 340731 | 690599 | 796117  |
| std       | udp      | 0.1      | 64      | 95690  | 115206 | 246714 | 397087 | 451850  |
| tokio     | udp      | 0.1      | 64      | 156775 | 237667 | 403690 | 584389 | 1031179 |
