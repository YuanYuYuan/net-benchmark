#!/usr/bin/env nu

let result_dir = "_results_netbench_test"
let runtime = 10  # Short runtime for testing

# Clean and create results directory
rm -rf $result_dir
mkdir $result_dir

let log_file = $result_dir | path join $"(date now | format date "%Y-%m-%d-%T").log"
let ts = date now | format date "%Y%m%d.%H%M%S"

# Test parameters - simplified for testing
let intervals = [0.1, 0.01, 0.001, 0.0001, 0.0]
let payloads = [64]

# Network configuration
let tcp_ping_remote = "127.0.0.1:9009"
let tcp_ping_local = "127.0.0.1:9009"
let udp_ping_remote = "127.0.0.1:9009"
let udp_ping_local = "127.0.0.1:9999"

# Binary path - unified net-benchmark tool
let net_benchmark = "./target/release/net-benchmark"

# Test more frameworks
let frameworks = ["std", "async-std", "tokio", "smol"]

def cleanup [] {
    try {
        pkill net-benchmark
    }
}

def plog [message: string] {
    let timestamp = date now | format date "%F-%T"
    let log_msg = $"[($timestamp)]: ($message)"
    print $log_msg
    $log_msg | save -a $log_file
}

cleanup

def make_pong [framework: string, protocol: string, payload: int, cpus: string, local_addr: string] {
    plog $"[ RUN ] Running ($framework) pong ($protocol)"
    taskset -c $cpus $net_benchmark --mode pong --protocol $protocol --backend $framework --address $local_addr --size $payload o+e> _pong.log
}

def make_ping [framework: string, protocol: string, payload: int, interval: float, duration: int, cpus: string, local_addr: string, remote_addr: string] {
    let log_file_name = $"($result_dir)/($framework)-ping-($protocol)-($ts)-($payload)-($interval).csv"

    plog $"[ RUN ] Running ($framework) ping ($protocol)"

    taskset -c $cpus $net_benchmark --mode ping --protocol $protocol --backend $framework --address $local_addr --remote $remote_addr --size $payload --interval $interval --duration $duration --csv | save $log_file_name

    plog $"[ DONE ] Running ($framework) ping ($protocol)"
}

plog "[ START ] Network benchmark test (simplified)"

# Test TCP and UDP protocols
let res = ["tcp"] | each {|protocol|
    $intervals | each {|interval|
        $payloads | each {|payload|
            $frameworks | each {|framework|
                plog $"[ START ] ($framework) ($protocol) with interval ($interval) payload ($payload)"

                let local_addr = if $protocol == "tcp" { $tcp_ping_local } else { $udp_ping_local }
                let remote_addr = if $protocol == "tcp" { $tcp_ping_remote } else { $udp_ping_remote }

                # Start pong in background
                let pong_id = job spawn {
                    try {
                        make_pong $framework $protocol $payload "0" $local_addr

                    }
                }

                sleep 2sec

                # Run ping
                make_ping $framework $protocol $payload $interval $runtime "1" $local_addr $remote_addr

                cleanup

                plog $"[ DONE ] ($framework) ($protocol) with interval ($interval) payload ($payload)"
                sleep 1sec
            }
        }
    }
}

cleanup
plog "[ DONE ] Network benchmark test completed"
