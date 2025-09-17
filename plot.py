#!/usr/bin/env python3
import pandas as pd
import plotly.express as px
import plotly.graph_objects as go
from plotly.subplots import make_subplots
from pathlib import Path
import argparse

def read_csv_files(csv_file):
    """Read the aggregated CSV file with percentile data"""
    df = pd.read_csv(csv_file)
    return df

def convert_to_microseconds(df):
    """Convert nanosecond percentile values to microseconds"""
    percentile_cols = ['p01', 'p05', 'p50', 'p95', 'p99']
    for col in percentile_cols:
        df[f'{col}_us'] = df[col] / 1000  # Convert ns to μs
    return df

def interval_to_label(interval):
    """Convert interval to human-readable frequency label"""
    if interval == 0:
        return "Max Rate"
    elif interval == 0.1:
        return "10 Hz"
    elif interval == 0.01:
        return "100 Hz"
    elif interval == 0.001:
        return "1 KHz"
    elif interval == 0.0001:
        return "10 KHz"
    else:
        return f"{1/interval:.0f} Hz" if interval > 0 else "Max Rate"

def create_plot_data(df, protocol, percentile):
    """Create plot data for a specific protocol and percentile"""
    protocol_data = df[df['protocol'] == protocol].copy()
    protocol_data['interval_label'] = protocol_data['interval'].apply(interval_to_label)
    return protocol_data

def create_combined_plot(df):
    """Create a single figure with 6 subplots for [tcp, udp] x [p05, p50, p95]"""

    protocols = ['tcp', 'udp']
    percentiles = ['p05', 'p50', 'p95']

    # Create subplots with 2 rows (tcp, udp) and 3 columns (p05, p50, p95)
    fig = make_subplots(
        rows=2, cols=3,
        subplot_titles=[f'{protocol.upper()} {percentile.upper()}'
                       for protocol in protocols
                       for percentile in percentiles],
        vertical_spacing=0.08,
        horizontal_spacing=0.06
    )

    # Color map for backends
    colors = {
        'async-std': '#1f77b4',
        'smol': '#ff7f0e',
        'std': '#2ca02c',
        'tokio': '#d62728'
    }

    for row, protocol in enumerate(protocols, 1):
        protocol_data = df[df['protocol'] == protocol].copy()

        if len(protocol_data) == 0:
            continue

        # Sort by interval for consistent x-axis ordering
        interval_order = protocol_data.sort_values('interval', ascending=False)['interval_label'].unique()

        for col, percentile in enumerate(percentiles, 1):
            # Add traces for each backend
            for backend in protocol_data['backend'].unique():
                backend_data = protocol_data[protocol_data['backend'] == backend].copy()
                backend_data = backend_data.sort_values('interval', ascending=False)

                fig.add_trace(
                    go.Scatter(
                        x=backend_data['interval_label'],
                        y=backend_data[f'{percentile}_us'],
                        mode='lines+markers',
                        name=backend,
                        line=dict(color=colors.get(backend, '#000000')),
                        showlegend=(row == 1 and col == 1),  # Only show legend once
                        legendgroup=backend  # Group legend items by backend
                    ),
                    row=row, col=col
                )

            # Update subplot axes
            fig.update_xaxes(
                categoryorder='array',
                categoryarray=interval_order,
                tickangle=-45,
                row=row, col=col
            )
            fig.update_yaxes(type="log", row=row, col=col)

    # Update layout
    payload_size = df['payload'].iloc[0] if len(df) > 0 else 64
    fig.update_layout(
        title_text=f'RTT Latency Comparison - {payload_size} bytes payload (μs)',
        title_x=0.5,
        # height='100vh',
        # width='100vw',
        showlegend=True,
        legend=dict(
            orientation="h",
            yanchor="bottom",
            y=1.02,
            xanchor="right",
            x=1
        )
    )

    # Save as HTML
    output_path = "_rtt_comparison.html"
    fig.write_html(str(output_path))
    print(f"Combined plot saved to: {output_path}")

    return fig

def main():
    parser = argparse.ArgumentParser(description='Create combined plot with 6 subplots for [tcp, udp] x [p05, p50, p95] percentiles')
    parser.add_argument('-f', '--file', help='CSV file with percentile data', required=True)

    args = parser.parse_args()

    print(f"Reading CSV file: {args.file}")

    # Read and process data
    df = read_csv_files(args.file)
    print(f"Loaded {len(df)} rows")

    # Convert nanoseconds to microseconds
    df = convert_to_microseconds(df)

    # Add interval labels
    df['interval_label'] = df['interval'].apply(interval_to_label)

    # Create combined plot with 6 subplots
    print("Creating combined plot with 6 subplots...")
    create_combined_plot(df)

    print("Created 1 combined plot with 6 subplots")

if __name__ == '__main__':
    main()
