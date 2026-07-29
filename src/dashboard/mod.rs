use axum::response::Html;

/// HTML content for embedded SurgeShield Telemetry Dashboard
pub const DASHBOARD_HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>SurgeShield 🛡️ Telemetry Dashboard</title>
    <script src="https://cdn.jsdelivr.net/npm/chart.js"></script>
    <style>
        :root {
            --bg-color: #0f172a;
            --card-bg: #1e293b;
            --accent-green: #10b981;
            --accent-red: #ef4444;
            --accent-blue: #3b82f6;
            --text-color: #f8fafc;
            --text-muted: #94a3b8;
            --border-color: #334155;
        }
        body {
            margin: 0;
            font-family: system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Oxygen, Ubuntu, Cantarell, sans-serif;
            background-color: var(--bg-color);
            color: var(--text-color);
            padding: 2rem;
        }
        .header {
            display: flex;
            justify-content: space-between;
            align-items: center;
            border-bottom: 1px solid var(--border-color);
            padding-bottom: 1rem;
            margin-bottom: 2rem;
        }
        .header h1 {
            margin: 0;
            font-size: 1.8rem;
            display: flex;
            align-items: center;
            gap: 0.5rem;
        }
        .badge {
            background: rgba(16, 185, 129, 0.2);
            color: var(--accent-green);
            padding: 0.3rem 0.8rem;
            border-radius: 9999px;
            font-size: 0.85rem;
            border: 1px solid var(--accent-green);
        }
        .grid {
            display: grid;
            grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
            gap: 1.5rem;
            margin-bottom: 2rem;
        }
        .card {
            background-color: var(--card-bg);
            border: 1px solid var(--border-color);
            border-radius: 0.75rem;
            padding: 1.5rem;
            box-shadow: 0 4px 6px -1px rgba(0, 0, 0, 0.1);
        }
        .card h3 {
            margin: 0 0 0.5rem 0;
            font-size: 0.9rem;
            color: var(--text-muted);
            text-transform: uppercase;
            letter-spacing: 0.05em;
        }
        .card .stat {
            font-size: 2rem;
            font-weight: 700;
        }
        .stat-green { color: var(--accent-green); }
        .stat-red { color: var(--accent-red); }
        .stat-blue { color: var(--accent-blue); }
        .chart-container {
            position: relative;
            height: 320px;
            width: 100%;
        }
        .charts-grid {
            display: grid;
            grid-template-columns: 2fr 1fr;
            gap: 1.5rem;
        }
        @media (max-width: 900px) {
            .charts-grid { grid-template-columns: 1fr; }
        }
    </style>
</head>
<body>
    <div class="header">
        <h1>🛡️ SurgeShield Telemetry Dashboard</h1>
        <span class="badge">● Live Observability</span>
    </div>

    <div class="grid">
        <div class="card">
            <h3>Allowed Requests (200 OK)</h3>
            <div class="stat stat-green" id="stat-allowed">0</div>
        </div>
        <div class="card">
            <h3>Blocked Requests (429 Too Many Requests)</h3>
            <div class="stat stat-red" id="stat-blocked">0</div>
        </div>
        <div class="card">
            <h3>Avg Evaluation Latency</h3>
            <div class="stat stat-blue" id="stat-latency">&lt; 0.1 ms</div>
        </div>
    </div>

    <div class="charts-grid">
        <div class="card">
            <h3>Real-Time Traffic Flow (Requests / sec)</h3>
            <div class="chart-container">
                <canvas id="trafficChart"></canvas>
            </div>
        </div>
        <div class="card">
            <h3>Traffic Distribution</h3>
            <div class="chart-container">
                <canvas id="ratioChart"></canvas>
            </div>
        </div>
    </div>

    <script>
        const ctxTraffic = document.getElementById('trafficChart').getContext('2d');
        const ctxRatio = document.getElementById('ratioChart').getContext('2d');

        const trafficChart = new Chart(ctxTraffic, {
            type: 'line',
            data: {
                labels: [],
                datasets: [
                    {
                        label: 'Allowed (200 OK)',
                        borderColor: '#10b981',
                        backgroundColor: 'rgba(16, 185, 129, 0.1)',
                        data: [],
                        fill: true,
                        tension: 0.3
                    },
                    {
                        label: 'Blocked (429 Rate Limited)',
                        borderColor: '#ef4444',
                        backgroundColor: 'rgba(239, 68, 68, 0.1)',
                        data: [],
                        fill: true,
                        tension: 0.3
                    }
                ]
            },
            options: {
                responsive: true,
                maintainAspectRatio: false,
                scales: {
                    x: { grid: { color: '#334155' }, ticks: { color: '#94a3b8' } },
                    y: { grid: { color: '#334155' }, ticks: { color: '#94a3b8' }, beginAtZero: true }
                },
                plugins: { legend: { labels: { color: '#f8fafc' } } }
            }
        });

        const ratioChart = new Chart(ctxRatio, {
            type: 'doughnut',
            data: {
                labels: ['Allowed', 'Blocked'],
                datasets: [{
                    data: [1, 0],
                    backgroundColor: ['#10b981', '#ef4444'],
                    borderWidth: 0
                }]
            },
            options: {
                responsive: true,
                maintainAspectRatio: false,
                plugins: { legend: { labels: { color: '#f8fafc' } } }
            }
        });

        let allowedCount = 0;
        let blockedCount = 0;

        async function fetchMetrics() {
            try {
                const res = await fetch('/metrics');
                if (!res.ok) return;
                const text = await res.text();
                
                let allowed = 0;
                let blocked = 0;

                text.split('\n').forEach(line => {
                    const trimmed = line.trim();
                    if (!trimmed || trimmed.startsWith('#')) return;

                    if (trimmed.includes('surgeshield_requests_allowed_total')) {
                        const parts = trimmed.split(/\s+/);
                        const val = parseInt(parts[parts.length - 1], 10);
                        if (!isNaN(val)) allowed += val;
                    } else if (trimmed.includes('surgeshield_requests_blocked_total')) {
                        const parts = trimmed.split(/\s+/);
                        const val = parseInt(parts[parts.length - 1], 10);
                        if (!isNaN(val)) blocked += val;
                    }
                });

                document.getElementById('stat-allowed').innerText = allowed;
                document.getElementById('stat-blocked').innerText = blocked;

                const now = new Date().toLocaleTimeString();
                if (trafficChart.data.labels.length > 15) {
                    trafficChart.data.labels.shift();
                    trafficChart.data.datasets[0].data.shift();
                    trafficChart.data.datasets[1].data.shift();
                }

                const diffAllowed = Math.max(0, allowed - allowedCount);
                const diffBlocked = Math.max(0, blocked - blockedCount);
                allowedCount = allowed;
                blockedCount = blocked;

                trafficChart.data.labels.push(now);
                trafficChart.data.datasets[0].data.push(diffAllowed);
                trafficChart.data.datasets[1].data.push(diffBlocked);
                trafficChart.update();

                ratioChart.data.datasets[0].data = [allowed || 1, blocked];
                ratioChart.update();

            } catch (e) { console.error(e); }
        }

        setInterval(fetchMetrics, 1000);
        fetchMetrics();
    </script>
</body>
</html>
"#;

/// Axum route handler serving the embedded visual dashboard
pub async fn render_dashboard() -> Html<&'static str> {
    Html(DASHBOARD_HTML)
}
