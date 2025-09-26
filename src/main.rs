use clap::Parser;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::*;
use std::thread;
use std::time::{Duration, Instant};

const MAX_SAMPLES: usize = 100_000_000;

fn format_output(
    csv: bool,
    backend: &str,
    protocol: &str,
    count: u64,
    interval: f64,
    payload_len: usize,
    sample: Duration,
) {
    if csv {
        println!(
            "{},{},rtt,{},{},{},{},ns",
            backend,
            protocol,
            count,
            interval,
            payload_len,
            sample.as_nanos()
        );
    } else {
        println!("{} bytes: seq={} time={:?}", payload_len, count, sample);
    }
}

#[derive(Parser, Debug)]
#[clap(name = "net-benchmark")]
#[clap(about = "Unified network benchmarking tool with runtime selection")]
struct Args {
    #[clap(long, value_enum, default_value = "ping")]
    mode: Mode,

    #[clap(long, value_enum, default_value = "tcp")]
    protocol: Protocol,

    #[clap(long, default_value = "tokio")]
    backend: String,

    #[clap(long, short = 'a', help = "common address")]
    address: SocketAddr,

    #[clap(long, short = 's', help = "Payload size in bytes")]
    size: usize,

    #[clap(
        long,
        short = 'l',
        help = "local address (required for UDP ping mode)"
    )]
    local: Option<SocketAddr>,

    #[clap(
        long,
        short = 'i',
        help = "Interval between pings (ping mode only)",
        default_value = "0.1"
    )]
    interval: f64,

    #[clap(
        short,
        long,
        help = "Duration in seconds (ping mode only)",
        default_value = "5"
    )]
    duration: u64,

    #[clap(short, long, help = "Output CSV format")]
    csv: bool,

}

#[derive(clap::ValueEnum, Clone, Debug)]
enum Mode {
    Ping,
    Pong,
}

#[derive(clap::ValueEnum, Clone, Debug)]
enum Protocol {
    Tcp,
    Udp,
}

// Tokio implementations
mod tokio_impl {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream, UdpSocket};
    use tokio::task;
    use tokio::time;

    pub async fn tcp_pong(addr: SocketAddr, size: usize) -> Result<(), Box<dyn std::error::Error>> {
        let listener = TcpListener::bind(addr).await?;
        println!("Tokio TCP pong server listening on {}", addr);

        loop {
            let (mut stream, _src) = listener.accept().await?;
            stream.set_nodelay(true)?;
            task::spawn(async move {
                let mut buf = vec![0u8; size];
                loop {
                    match stream.read_exact(&mut buf).await {
                        Ok(_) => {
                            if stream.write_all(&buf).await.is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
            });
        }
    }

    pub async fn tcp_ping(
        address: SocketAddr,
        size: usize,
        interval: f64,
        csv: bool,
        flag: Arc<AtomicBool>,
        backend: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut stream = TcpStream::connect(address).await?;
        stream.set_nodelay(true)?;
        let mut count: u64 = 0;
        let mut payload = vec![0u8; size];
        let mut samples = Vec::with_capacity(MAX_SAMPLES);

        while flag.load(Relaxed) {
            let count_bytes: [u8; 8] = count.to_le_bytes();
            payload[0..8].copy_from_slice(&count_bytes);
            let now = Instant::now();

            stream.write_all(&payload).await.unwrap();
            stream.read_exact(&mut payload).await.unwrap();
            let elapsed = now.elapsed();
            samples.push(elapsed);

            time::sleep(Duration::from_secs_f64(interval)).await;
            count = count.wrapping_add(1);
        }

        stream.shutdown().await.unwrap();

        for s in samples {
            format_output(csv, backend, "tcp", count, interval, payload.len(), s);
        }
        Ok(())
    }

    async fn udp_read_exact(
        socket: &Arc<UdpSocket>,
        buffer: &mut [u8],
    ) -> Result<SocketAddr, Box<dyn std::error::Error>> {
        let mut read: usize = 0;
        let mut sender_addr = None;
        while read < buffer.len() {
            let (n, addr) = socket.recv_from(&mut buffer[read..]).await?;
            if sender_addr.is_none() {
                sender_addr = Some(addr);
            }
            read += n;
        }
        Ok(sender_addr.unwrap())
    }

    pub async fn udp_pong(addr: SocketAddr, size: usize) -> Result<(), Box<dyn std::error::Error>> {
        let socket = Arc::new(UdpSocket::bind(addr).await?);
        let mut buf = vec![0u8; size];
        println!("Tokio UDP pong server listening on {}", addr);

        loop {
            let addr = udp_read_exact(&socket, &mut buf).await?;
            socket.send_to(&buf, addr).await?;
        }
    }

    pub async fn udp_ping(
        address: SocketAddr,
        local: SocketAddr,
        size: usize,
        interval: f64,
        csv: bool,
        flag: Arc<AtomicBool>,
        backend: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let socket = Arc::new(UdpSocket::bind(local).await?);
        let mut count: u64 = 0;
        let mut payload = vec![0u8; size];
        let mut samples = Vec::with_capacity(MAX_SAMPLES);

        while flag.load(Relaxed) {
            let count_bytes: [u8; 8] = count.to_le_bytes();
            payload[0..8].copy_from_slice(&count_bytes);
            let now = Instant::now();

            socket.send_to(&payload, address).await?;
            udp_read_exact(&socket, &mut payload).await?;
            let elapsed = now.elapsed();
            samples.push(elapsed);

            time::sleep(Duration::from_secs_f64(interval)).await;
            count = count.wrapping_add(1);
        }

        for s in samples {
            format_output(csv, backend, "udp", count, interval, payload.len(), s);
        }
        Ok(())
    }
}

// Async-std implementations
mod async_std_impl {
    use super::*;
    use async_std::net::{TcpListener, TcpStream, UdpSocket};
    use async_std::prelude::*;
    use async_std::task;

    pub async fn tcp_pong(addr: SocketAddr, size: usize) -> Result<(), Box<dyn std::error::Error>> {
        let listener = TcpListener::bind(addr).await?;
        let mut incoming = listener.incoming();
        println!("Async-std TCP pong server listening on {}", addr);

        while let Some(stream) = incoming.next().await {
            let mut stream = stream?;
            stream.set_nodelay(true)?;
            task::spawn(async move {
                let mut buf = vec![0u8; size];
                loop {
                    match stream.read_exact(&mut buf).await {
                        Ok(_) => {
                            if stream.write_all(&buf).await.is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
            });
        }
        Ok(())
    }

    pub async fn tcp_ping(
        address: SocketAddr,
        size: usize,
        interval: f64,
        csv: bool,
        flag: Arc<AtomicBool>,
        backend: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut stream = TcpStream::connect(address).await?;
        stream.set_nodelay(true)?;
        let mut count: u64 = 0;
        let mut payload = vec![0u8; size];
        let mut samples = Vec::with_capacity(MAX_SAMPLES);

        while flag.load(Relaxed) {
            let count_bytes: [u8; 8] = count.to_le_bytes();
            payload[0..8].copy_from_slice(&count_bytes);
            let now = Instant::now();

            stream.write_all(&payload).await.unwrap();
            stream.read_exact(&mut payload).await.unwrap();
            let elapsed = now.elapsed();
            samples.push(elapsed);

            task::sleep(Duration::from_secs_f64(interval)).await;
            count = count.wrapping_add(1);
        }

        for s in samples {
            format_output(csv, backend, "tcp", count, interval, payload.len(), s);
        }
        Ok(())
    }

    async fn udp_read_exact(
        socket: &Arc<UdpSocket>,
        buffer: &mut [u8],
    ) -> Result<SocketAddr, Box<dyn std::error::Error>> {
        let mut read: usize = 0;
        let mut sender_addr = None;
        while read < buffer.len() {
            let (n, addr) = socket.recv_from(&mut buffer[read..]).await?;
            if sender_addr.is_none() {
                sender_addr = Some(addr);
            }
            read += n;
        }
        Ok(sender_addr.unwrap())
    }

    pub async fn udp_pong(addr: SocketAddr, size: usize) -> Result<(), Box<dyn std::error::Error>> {
        let socket = Arc::new(UdpSocket::bind(addr).await?);
        let mut buf = vec![0u8; size];
        println!("Async-std UDP pong server listening on {}", addr);

        loop {
            let addr = udp_read_exact(&socket, &mut buf).await?;
            socket.send_to(&buf, addr).await?;
        }
    }

    pub async fn udp_ping(
        address: SocketAddr,
        local: SocketAddr,
        size: usize,
        interval: f64,
        csv: bool,
        flag: Arc<AtomicBool>,
        backend: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let socket = Arc::new(UdpSocket::bind(local).await?);
        let mut count: u64 = 0;
        let mut payload = vec![0u8; size];
        let mut samples = Vec::with_capacity(MAX_SAMPLES);

        while flag.load(Relaxed) {
            let count_bytes: [u8; 8] = count.to_le_bytes();
            payload[0..8].copy_from_slice(&count_bytes);
            let now = Instant::now();

            socket.send_to(&payload, address).await?;
            udp_read_exact(&socket, &mut payload).await?;
            let elapsed = now.elapsed();
            samples.push(elapsed);

            task::sleep(Duration::from_secs_f64(interval)).await;
            count = count.wrapping_add(1);
        }

        for s in samples {
            format_output(csv, backend, "udp", count, interval, payload.len(), s);
        }
        Ok(())
    }
}

// Smol implementations
mod smol_impl {
    use super::*;
    use smol::Timer;
    use smol::net::{TcpListener, TcpStream, UdpSocket};
    use smol::prelude::*;

    pub async fn tcp_pong(addr: SocketAddr, size: usize) -> Result<(), Box<dyn std::error::Error>> {
        let listener = TcpListener::bind(addr).await?;
        println!("Smol TCP pong server listening on {}", addr);

        loop {
            let (mut stream, _src) = listener.accept().await?;
            stream.set_nodelay(true)?;
            smol::spawn(async move {
                let mut buf = vec![0u8; size];
                loop {
                    match stream.read_exact(&mut buf).await {
                        Ok(_) => {
                            if stream.write_all(&buf).await.is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
            })
            .detach();
        }
    }

    pub async fn tcp_ping(
        address: SocketAddr,
        size: usize,
        interval: f64,
        csv: bool,
        flag: Arc<AtomicBool>,
        backend: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut stream = TcpStream::connect(address).await?;
        stream.set_nodelay(true)?;
        let mut count: u64 = 0;
        let mut payload = vec![0u8; size];
        let mut samples = Vec::with_capacity(MAX_SAMPLES);

        while flag.load(Relaxed) {
            let count_bytes: [u8; 8] = count.to_le_bytes();
            payload[0..8].copy_from_slice(&count_bytes);
            let now = Instant::now();

            stream.write_all(&payload).await.unwrap();
            stream.read_exact(&mut payload).await.unwrap();
            let elapsed = now.elapsed();
            samples.push(elapsed);

            Timer::after(Duration::from_secs_f64(interval)).await;
            count = count.wrapping_add(1);
        }

        for s in samples {
            format_output(csv, backend, "tcp", count, interval, payload.len(), s);
        }
        Ok(())
    }

    async fn udp_read_exact(
        socket: &Arc<UdpSocket>,
        buffer: &mut [u8],
    ) -> Result<SocketAddr, Box<dyn std::error::Error>> {
        let mut read: usize = 0;
        let mut sender_addr = None;
        while read < buffer.len() {
            let (n, addr) = socket.recv_from(&mut buffer[read..]).await?;
            if sender_addr.is_none() {
                sender_addr = Some(addr);
            }
            read += n;
        }
        Ok(sender_addr.unwrap())
    }

    pub async fn udp_pong(addr: SocketAddr, size: usize) -> Result<(), Box<dyn std::error::Error>> {
        let socket = Arc::new(UdpSocket::bind(addr).await?);
        let mut buf = vec![0u8; size];
        println!("Smol UDP pong server listening on {}", addr);

        loop {
            let addr = udp_read_exact(&socket, &mut buf).await?;
            socket.send_to(&buf, addr).await?;
        }
    }

    pub async fn udp_ping(
        address: SocketAddr,
        local: SocketAddr,
        size: usize,
        interval: f64,
        csv: bool,
        flag: Arc<AtomicBool>,
        backend: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let socket = Arc::new(UdpSocket::bind(local).await?);
        let mut count: u64 = 0;
        let mut payload = vec![0u8; size];
        let mut samples = Vec::with_capacity(MAX_SAMPLES);

        while flag.load(Relaxed) {
            let count_bytes: [u8; 8] = count.to_le_bytes();
            payload[0..8].copy_from_slice(&count_bytes);
            let now = Instant::now();

            socket.send_to(&payload, address).await?;
            udp_read_exact(&socket, &mut payload).await?;
            let elapsed = now.elapsed();
            samples.push(elapsed);

            Timer::after(Duration::from_secs_f64(interval)).await;
            count = count.wrapping_add(1);
        }

        for s in samples {
            format_output(csv, backend, "udp", count, interval, payload.len(), s);
        }
        Ok(())
    }
}

// Std implementations
mod std_impl {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream, UdpSocket};

    pub fn tcp_pong(addr: SocketAddr, size: usize) -> Result<(), Box<dyn std::error::Error>> {
        let listener = TcpListener::bind(addr)?;
        println!("Std TCP pong server listening on {}", addr);

        for stream in listener.incoming() {
            let stream = stream?;
            stream.set_nodelay(true)?;
            thread::spawn(move || {
                handle_tcp_client(stream, size);
            });
        }
        Ok(())
    }

    fn handle_tcp_client(mut stream: TcpStream, size: usize) {
        let mut buf = vec![0u8; size];
        loop {
            match stream.read_exact(&mut buf) {
                Ok(_) => {
                    if stream.write_all(&buf).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    }

    pub fn tcp_ping(
        address: SocketAddr,
        size: usize,
        interval: f64,
        csv: bool,
        flag: Arc<AtomicBool>,
        backend: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut stream = TcpStream::connect(address)?;
        stream.set_nodelay(true)?;
        let mut count: u64 = 0;
        let mut payload = vec![0u8; size];
        let mut samples = Vec::with_capacity(MAX_SAMPLES);

        while flag.load(Relaxed) {
            let count_bytes: [u8; 8] = count.to_le_bytes();
            payload[0..8].copy_from_slice(&count_bytes);
            let now = Instant::now();

            stream.write_all(&payload).unwrap();
            stream.read_exact(&mut payload).unwrap();
            let elapsed = now.elapsed();
            samples.push(elapsed);

            thread::sleep(Duration::from_secs_f64(interval));
            count = count.wrapping_add(1);
        }

        for s in samples {
            format_output(csv, backend, "tcp", count, interval, payload.len(), s);
        }
        Ok(())
    }

    fn udp_read_exact(
        socket: &UdpSocket,
        buffer: &mut [u8],
    ) -> Result<SocketAddr, Box<dyn std::error::Error>> {
        let mut read: usize = 0;
        let mut sender_addr = None;
        while read < buffer.len() {
            let (n, addr) = socket.recv_from(&mut buffer[read..])?;
            if sender_addr.is_none() {
                sender_addr = Some(addr);
            }
            read += n;
        }
        Ok(sender_addr.unwrap())
    }

    pub fn udp_pong(addr: SocketAddr, size: usize) -> Result<(), Box<dyn std::error::Error>> {
        let socket = UdpSocket::bind(addr)?;
        let mut buf = vec![0u8; size];
        println!("Std UDP pong server listening on {}", addr);

        loop {
            let addr = udp_read_exact(&socket, &mut buf)?;
            socket.send_to(&buf, addr)?;
        }
    }

    pub fn udp_ping(
        address: SocketAddr,
        local: SocketAddr,
        size: usize,
        interval: f64,
        csv: bool,
        flag: Arc<AtomicBool>,
        backend: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let socket = UdpSocket::bind(local)?;
        let mut count: u64 = 0;
        let mut payload = vec![0u8; size];
        let mut samples = Vec::with_capacity(MAX_SAMPLES);

        while flag.load(Relaxed) {
            let count_bytes: [u8; 8] = count.to_le_bytes();
            payload[0..8].copy_from_slice(&count_bytes);
            let now = Instant::now();

            socket.send_to(&payload, address)?;
            udp_read_exact(&socket, &mut payload)?;
            let elapsed = now.elapsed();
            samples.push(elapsed);

            thread::sleep(Duration::from_secs_f64(interval));
            count = count.wrapping_add(1);
        }

        for s in samples {
            format_output(csv, backend, "udp", count, interval, payload.len(), s);
        }
        Ok(())
    }
}

fn main() {
    let args = Args::parse();

    // Validate arguments based on mode and protocol
    match (&args.mode, &args.protocol) {
        (Mode::Ping, Protocol::Udp) => {
            if args.local.is_none() {
                eprintln!("UDP ping mode requires local address");
                std::process::exit(1);
            }
        }
        (Mode::Pong, _) => {
            if args.local.is_some() {
                eprintln!("Pong mode does not use local address");
            }
        }
        _ => {}
    }

    let flag = Arc::new(AtomicBool::new(true));

    match args.backend.as_str() {
        "tokio" => run_tokio(args, flag),
        "tokio-tp" => run_tokio_tp(args, flag),
        "async-std" => run_async_std(args, flag),
        "smol" => run_smol(args, flag),
        "std" => run_std(args, flag),
        _ => {
            eprintln!(
                "Invalid backend: {}. Use one of: tokio, tokio-tp, async-std, smol, std",
                args.backend
            );
            std::process::exit(1);
        }
    }
}


fn run_tokio_tp(args: Args, flag: Arc<AtomicBool>) {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .priority(thread_priority::ThreadPriority::Max)
        .build()
        .unwrap()
        .block_on(async move {
            match (&args.mode, &args.protocol) {
                (Mode::Pong, Protocol::Tcp) => {
                    tokio_impl::tcp_pong(args.address, args.size).await.unwrap();
                }
                (Mode::Pong, Protocol::Udp) => {
                    tokio_impl::udp_pong(args.address, args.size).await.unwrap();
                }
                (Mode::Ping, Protocol::Tcp) => {
                    let duration = args.duration;
                    let interval = args.interval;

                    // Start timer task
                    let timer_flag = flag.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(duration)).await;
                        timer_flag.store(false, Relaxed);
                    });

                    tokio_impl::tcp_ping(
                        args.address,
                        args.size,
                        interval,
                        args.csv,
                        flag,
                        &args.backend,
                    )
                    .await
                    .unwrap();
                }
                (Mode::Ping, Protocol::Udp) => {
                    let duration = args.duration;
                    let interval = args.interval;
                    let local = args.local.unwrap();

                    // Start timer task
                    let timer_flag = flag.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(duration)).await;
                        timer_flag.store(false, Relaxed);
                    });

                    tokio_impl::udp_ping(
                        args.address,
                        local,
                        args.size,
                        interval,
                        args.csv,
                        flag,
                        &args.backend,
                    )
                    .await
                    .unwrap();
                }
            }
        });
}

fn run_tokio(args: Args, flag: Arc<AtomicBool>) {
    tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(async move {
            match (&args.mode, &args.protocol) {
                (Mode::Pong, Protocol::Tcp) => {
                    tokio_impl::tcp_pong(args.address, args.size).await.unwrap();
                }
                (Mode::Pong, Protocol::Udp) => {
                    tokio_impl::udp_pong(args.address, args.size).await.unwrap();
                }
                (Mode::Ping, Protocol::Tcp) => {
                    let duration = args.duration;
                    let interval = args.interval;

                    // Start timer task
                    let timer_flag = flag.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(duration)).await;
                        timer_flag.store(false, Relaxed);
                    });

                    tokio_impl::tcp_ping(
                        args.address,
                        args.size,
                        interval,
                        args.csv,
                        flag,
                        &args.backend,
                    )
                    .await
                    .unwrap();
                }
                (Mode::Ping, Protocol::Udp) => {
                    let duration = args.duration;
                    let interval = args.interval;
                    let local = args.local.unwrap();

                    // Start timer task
                    let timer_flag = flag.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(duration)).await;
                        timer_flag.store(false, Relaxed);
                    });

                    tokio_impl::udp_ping(
                        args.address,
                        local,
                        args.size,
                        interval,
                        args.csv,
                        flag,
                        &args.backend,
                    )
                    .await
                    .unwrap();
                }
            }
        });
}

fn run_async_std(args: Args, flag: Arc<AtomicBool>) {
    async_std::task::block_on(async move {
        match (&args.mode, &args.protocol) {
            (Mode::Pong, Protocol::Tcp) => {
                async_std_impl::tcp_pong(args.address, args.size)
                    .await
                    .unwrap();
            }
            (Mode::Pong, Protocol::Udp) => {
                async_std_impl::udp_pong(args.address, args.size)
                    .await
                    .unwrap();
            }
            (Mode::Ping, Protocol::Tcp) => {
                let duration = args.duration;
                let interval = args.interval;

                // Start timer task
                let timer_flag = flag.clone();
                async_std::task::spawn(async move {
                    async_std::task::sleep(Duration::from_secs(duration)).await;
                    timer_flag.store(false, Relaxed);
                });

                async_std_impl::tcp_ping(
                    args.address,
                    args.size,
                    interval,
                    args.csv,
                    flag,
                    &args.backend,
                )
                .await
                .unwrap();
            }
            (Mode::Ping, Protocol::Udp) => {
                let duration = args.duration;
                let interval = args.interval;
                let local = args.local.unwrap();

                // Start timer task
                let timer_flag = flag.clone();
                async_std::task::spawn(async move {
                    async_std::task::sleep(Duration::from_secs(duration)).await;
                    timer_flag.store(false, Relaxed);
                });

                async_std_impl::udp_ping(
                    args.address,
                    local,
                    args.size,
                    interval,
                    args.csv,
                    flag,
                    &args.backend,
                )
                .await
                .unwrap();
            }
        }
    });
}

fn run_smol(args: Args, flag: Arc<AtomicBool>) {
    smol::block_on(async move {
        match (&args.mode, &args.protocol) {
            (Mode::Pong, Protocol::Tcp) => {
                smol_impl::tcp_pong(args.address, args.size).await.unwrap();
            }
            (Mode::Pong, Protocol::Udp) => {
                smol_impl::udp_pong(args.address, args.size).await.unwrap();
            }
            (Mode::Ping, Protocol::Tcp) => {
                let duration = args.duration;
                let interval = args.interval;

                // Start timer task
                let timer_flag = flag.clone();
                smol::spawn(async move {
                    smol::Timer::after(Duration::from_secs(duration)).await;
                    timer_flag.store(false, Relaxed);
                })
                .detach();

                smol_impl::tcp_ping(
                    args.address,
                    args.size,
                    interval,
                    args.csv,
                    flag,
                    &args.backend,
                )
                .await
                .unwrap();
            }
            (Mode::Ping, Protocol::Udp) => {
                let duration = args.duration;
                let interval = args.interval;
                let local = args.local.unwrap();

                // Start timer task
                let timer_flag = flag.clone();
                smol::spawn(async move {
                    smol::Timer::after(Duration::from_secs(duration)).await;
                    timer_flag.store(false, Relaxed);
                })
                .detach();

                smol_impl::udp_ping(
                    args.address,
                    local,
                    args.size,
                    interval,
                    args.csv,
                    flag,
                    &args.backend,
                )
                .await
                .unwrap();
            }
        }
    });
}

fn run_std(args: Args, flag: Arc<AtomicBool>) {
    match (&args.mode, &args.protocol) {
        (Mode::Pong, Protocol::Tcp) => {
            std_impl::tcp_pong(args.address, args.size).unwrap();
        }
        (Mode::Pong, Protocol::Udp) => {
            std_impl::udp_pong(args.address, args.size).unwrap();
        }
        (Mode::Ping, Protocol::Tcp) => {
            let duration = args.duration;
            let interval = args.interval;

            // Start timer thread
            let timer_flag = flag.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_secs(duration));
                timer_flag.store(false, Relaxed);
            });

            std_impl::tcp_ping(
                args.address,
                args.size,
                interval,
                args.csv,
                flag,
                &args.backend,
            )
            .unwrap();
        }
        (Mode::Ping, Protocol::Udp) => {
            let duration = args.duration;
            let interval = args.interval;
            let local = args.local.unwrap();

            // Start timer thread
            let timer_flag = flag.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_secs(duration));
                timer_flag.store(false, Relaxed);
            });

            std_impl::udp_ping(
                args.address,
                local,
                args.size,
                interval,
                args.csv,
                flag,
                &args.backend,
            )
            .unwrap();
        }
    }
}
