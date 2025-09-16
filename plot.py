#!/usr/bin/env python3
import pandas as pd
import plotly.express as px
from pathlib import Path
import argparse

def read_csv_files(data_dir):
    """Read all CSV files from the directory and combine them"""
    all_data = []

    for file_path in Path(data_dir).glob('*.csv'):
        df = pd.read_csv(file_path, names=['framework', 'transport', 'test', 'tasks', 'rate', 'payload', 'value', 'unit'])
        all_data.append(df)

    if not all_data:
        raise ValueError(f"No CSV files found in {data_dir}")

    return pd.concat(all_data, ignore_index=True)

def convert_to_seconds(df):
    """Convert values to seconds based on unit"""
    def convert_value(row):
        value, unit = row['value'], row['unit']
        if unit == 's':
            return value
        elif unit == 'ms':
            return value / 1000
        elif unit == 'us':
            return value / 1000000
        elif unit == 'ns':
            return value / 1000000000
        return value

    df['value_seconds'] = df.apply(convert_value, axis=1)
    return df

def rate_to_label(rate):
    """Convert rate to human-readable label"""
    if rate == 0:
        return "Inf Hz"
    elif rate == 0.1:
        return "10 Hz"
    elif rate == 0.01:
        return "100 Hz"
    elif rate == 0.001:
        return "1 KHz"
    elif rate == 0.0001:
        return "10 KHz"
    elif rate == 0.00001:
        return "100 KHz"
    elif rate == 0.000001:
        return "1 MHz"
    else:
        return f"{1/rate:.0f} Hz" if rate > 0 else "Inf Hz"

def compute_p50_by_framework_and_rate(df):
    """Compute p50 (median) for each framework and rate combination"""
    p50_data = df.groupby(['framework', 'rate', 'payload'])['value_seconds'].median().reset_index()
    p50_data['rate_label'] = p50_data['rate'].apply(rate_to_label)
    # Convert to microseconds for plotting
    p50_data['value_microseconds'] = p50_data['value_seconds'] * 1_000_000
    return p50_data

def create_comparison_plot(p50_data, output_file):
    """Create a line plot with rate on x-axis and median RTT on y-axis"""

    # Get payload size for title
    payload_size = p50_data['payload'].iloc[0] if len(p50_data) > 0 else 64

    fig = px.line(
        p50_data,
        x='rate_label',
        y='value_microseconds',
        color='framework',
        title=f'{payload_size} bytes RTT (μs)',
        labels={'value_microseconds': 'RTT P50 (μs)', 'rate_label': 'Rate'},
        markers=True
    )

    # Sort x-axis by rate value (not label)
    rate_order = p50_data.sort_values('rate', ascending=False)['rate_label'].unique()
    fig.update_xaxes(categoryorder='array', categoryarray=rate_order)

    fig.update_layout(
        yaxis_type="log",
        xaxis_tickangle=-45
    )

    # Save as HTML
    output_path = Path('_img') / f"{output_file}.html"
    output_path.parent.mkdir(exist_ok=True)

    fig.write_html(str(output_path))
    print(f"Plot saved to: {output_path}")

    # Print the median values as markdown table using pandas DataFrame
    print(f"\n## P50 (Median) RTT values for {payload_size} bytes payload (μs)\n")

    # Create a pivot table for better organization
    pivot_data = p50_data.pivot(index='rate_label', columns='framework', values='value_microseconds')

    # Reorder rows by rate (highest frequency first)
    pivot_data = pivot_data.reindex(rate_order)

    # Round to 2 decimal places
    pivot_data = pivot_data.round(2)

    # Use pandas built-in to_markdown with tabulate
    print(pivot_data.to_markdown(tablefmt='pipe', floatfmt='.2f'))

def main():
    parser = argparse.ArgumentParser(description='Simple RTT comparison plot')
    parser.add_argument('-d', '--data', help='Directory containing CSV files', required=True)
    parser.add_argument('-o', '--output', help='Output filename (without extension)', default='rtt_comparison')

    args = parser.parse_args()

    print(f"Reading CSV files from: {args.data}")

    # Read and process data
    df = read_csv_files(args.data)
    print(f"Loaded {len(df)} total samples")

    # Filter for RTT and TCP only
    df = df[(df['test'] == 'rtt') & (df['transport'] == 'tcp')]
    print(f"Filtered to {len(df)} RTT TCP samples")

    # Convert to seconds
    df = convert_to_seconds(df)

    # Compute P50 for each framework and rate
    p50_data = compute_p50_by_framework_and_rate(df)

    # Create and save plot
    create_comparison_plot(p50_data, args.output)

if __name__ == '__main__':
    main()
