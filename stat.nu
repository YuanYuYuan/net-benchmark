#!/usr/bin/env nu

let data = glob _results_netbench_test/*.csv
| par-each {|f|
    open -r $f
    | from csv --noheaders
    | rename backend protocol test count interval payload rtt unit
    | select backend protocol interval payload rtt
    | group-by backend protocol interval payload --to-table
    | each {|it|
        let rtts = $it.items.rtt | sort
        let len = ($rtts | length)
        let p01 = ($rtts | get ($len * 0.01 | math round))
        let p05 = ($rtts | get ($len * 0.05 | math round))
        let p50 = ($rtts | get ($len * 0.50 | math round))
        let p95 = ($rtts | get ($len * 0.95 | math round))
        let p99 = ($rtts | get ($len * 0.99 | math round))
        {
            backend: $it.backend
            protocol: $it.protocol
            interval: $it.interval
            payload: $it.payload
            p01: $p01
            p05: $p05
            p50: $p50
            p95: $p95
            p99: $p99
        }
    }
}
| flatten
| sort-by payload protocol interval backend

$data | to md -p | save -f _result.md
$data | to csv | save -f _result.csv

print $data
