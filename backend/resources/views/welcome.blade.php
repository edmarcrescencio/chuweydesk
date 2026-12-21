<!DOCTYPE html>
<html lang="{{ str_replace('_', '-', app()->getLocale()) }}">
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>ChuweyDesk — Self-Hosted Remote Desktop for Windows</title>
    <meta name="description" content="Low-latency, end-to-end encrypted Windows remote desktop over WebRTC with zero-knowledge unattended access and self-hosted control.">

    <link rel="preconnect" href="https://fonts.googleapis.com">
    <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
    <link href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500;600&family=Plus+Jakarta+Sans:wght@400;500;600;700&family=Syne:wght@600;700;800&display=swap" rel="stylesheet">

    <style>
        :root {
            --bg-void: #07090d;
            --bg-panel: #0d1118;
            --bg-panel-elevated: #121824;
            --ink-primary: #f3f5f9;
            --ink-secondary: #98a4bc;
            --ink-muted: #5c6882;
            --accent: #2563eb;
            --accent-bright: #4f86ff;
            --accent-glow: rgba(37, 99, 235, 0.34);
            --signal-green: #10b981;
            --signal-amber: #f59e0b;
            --line: rgba(255, 255, 255, 0.08);
            --line-strong: rgba(255, 255, 255, 0.15);
            --font-display: 'Syne', sans-serif;
            --font-body: 'Plus Jakarta Sans', sans-serif;
            --font-mono: 'JetBrains Mono', monospace;
            --radius-sm: 6px;
            --radius-md: 12px;
            --radius-lg: 18px;
            --max-w: 1240px;
        }

        *, *::before, *::after {
            box-sizing: border-box;
            margin: 0;
            padding: 0;
        }

        html {
            scroll-behavior: smooth;
            background: var(--bg-void);
            color: var(--ink-primary);
            font-family: var(--font-body);
            -webkit-font-smoothing: antialiased;
            -moz-osx-font-smoothing: grayscale;
        }

        body {
            min-height: 100vh;
            overflow-x: hidden;
            background:
                radial-gradient(ellipse 75% 50% at 72% 8%, rgba(37, 99, 235, 0.14), transparent 60%),
                radial-gradient(ellipse 45% 40% at 12% 35%, rgba(16, 185, 129, 0.05), transparent 65%),
                var(--bg-void);
            line-height: 1.6;
        }

        /* Subtle technical grid + film grain */
        body::before {
            content: "";
            position: fixed;
            inset: 0;
            pointer-events: none;
            z-index: 0;
            background-image:
                linear-gradient(to right, rgba(255, 255, 255, 0.022) 1px, transparent 1px),
                linear-gradient(to bottom, rgba(255, 255, 255, 0.022) 1px, transparent 1px);
            background-size: 64px 64px;
            mask-image: radial-gradient(ellipse 85% 75% at 50% 25%, #000 35%, transparent 100%);
        }

        a {
            color: inherit;
            text-decoration: none;
        }

        button {
            font: inherit;
            color: inherit;
            background: none;
            border: 0;
            cursor: pointer;
        }

        :focus-visible {
            outline: 2px solid var(--accent-bright);
            outline-offset: 3px;
        }

        .container {
            position: relative;
            z-index: 1;
            width: 100%;
            max-width: var(--max-w);
            margin: 0 auto;
            padding: 0 28px;
        }

        /* Navigation */
        .nav-wrap {
            position: sticky;
            top: 0;
            z-index: 40;
            backdrop-filter: blur(14px);
            -webkit-backdrop-filter: blur(14px);
            background: rgba(7, 9, 13, 0.72);
            border-bottom: 1px solid var(--line);
        }

        .nav {
            display: flex;
            align-items: center;
            justify-content: space-between;
            height: 70px;
            gap: 24px;
        }

        .brand {
            display: inline-flex;
            align-items: center;
            gap: 11px;
            font-family: var(--font-display);
            font-weight: 700;
            font-size: 1.15rem;
            letter-spacing: -0.02em;
        }

        .brand svg {
            width: 28px;
            height: 28px;
            flex-shrink: 0;
        }

        .nav-links {
            display: flex;
            align-items: center;
            gap: 30px;
            font-size: 0.9rem;
            color: var(--ink-secondary);
        }

        .nav-links a {
            transition: color 0.18s ease;
        }

        .nav-links a:hover {
            color: var(--ink-primary);
        }

        .nav-right {
            display: flex;
            align-items: center;
            gap: 14px;
        }

        .status-pill {
            display: inline-flex;
            align-items: center;
            gap: 8px;
            padding: 6px 12px;
            border-radius: 999px;
            border: 1px solid var(--line);
            background: rgba(13, 17, 24, 0.85);
            font-family: var(--font-mono);
            font-size: 0.74rem;
            color: var(--ink-secondary);
        }

        .status-dot {
            width: 7px;
            height: 7px;
            border-radius: 50%;
            background: var(--signal-green);
            box-shadow: 0 0 10px var(--signal-green);
            animation: pulseDot 2.4s ease-in-out infinite;
        }

        @keyframes pulseDot {
            0%, 100% { opacity: 1; transform: scale(1); }
            50% { opacity: 0.45; transform: scale(0.85); }
        }

        /* Buttons */
        .btn {
            display: inline-flex;
            align-items: center;
            justify-content: center;
            gap: 10px;
            padding: 12px 22px;
            border-radius: var(--radius-sm);
            font-weight: 600;
            font-size: 0.92rem;
            letter-spacing: -0.01em;
            transition: transform 0.18s ease, background 0.18s ease, border-color 0.18s ease, box-shadow 0.18s ease;
        }

        .btn-primary {
            background: var(--accent);
            color: #fff;
            box-shadow: 0 0 0 1px rgba(79, 134, 255, 0.45), 0 10px 30px -8px var(--accent-glow);
        }

        .btn-primary:hover {
            background: var(--accent-bright);
            transform: translateY(-1px);
            box-shadow: 0 0 0 1px rgba(147, 197, 253, 0.55), 0 14px 36px -6px var(--accent-glow);
        }

        .btn-ghost {
            border: 1px solid var(--line-strong);
            background: rgba(13, 17, 24, 0.6);
            color: var(--ink-primary);
        }

        .btn-ghost:hover {
            border-color: rgba(255, 255, 255, 0.32);
            background: rgba(255, 255, 255, 0.05);
        }

        .btn-sm {
            padding: 8px 15px;
            font-size: 0.84rem;
        }

        /* Hero */
        .hero {
            padding: 72px 0 64px;
            display: grid;
            grid-template-columns: minmax(0, 1.05fr) minmax(0, 1fr);
            gap: 48px;
            align-items: center;
        }

        .eyebrow {
            display: inline-flex;
            align-items: center;
            gap: 10px;
            font-family: var(--font-mono);
            font-size: 0.76rem;
            letter-spacing: 0.11em;
            text-transform: uppercase;
            color: var(--accent-bright);
            margin-bottom: 22px;
        }

        .eyebrow::before {
            content: "";
            width: 24px;
            height: 1px;
            background: var(--accent-bright);
        }

        .hero h1 {
            font-family: var(--font-display);
            font-weight: 800;
            font-size: clamp(2.65rem, 5.1vw, 4.35rem);
            line-height: 1.02;
            letter-spacing: -0.035em;
            margin-bottom: 24px;
        }

        .hero h1 .muted-line {
            color: var(--ink-secondary);
        }

        .hero-copy {
            font-size: 1.08rem;
            color: var(--ink-secondary);
            max-width: 510px;
            margin-bottom: 34px;
            line-height: 1.68;
        }

        .hero-actions {
            display: flex;
            flex-wrap: wrap;
            align-items: center;
            gap: 14px;
            margin-bottom: 42px;
        }

        .telemetry-strip {
            display: grid;
            grid-template-columns: repeat(3, minmax(0, 1fr));
            border-top: 1px solid var(--line);
            border-bottom: 1px solid var(--line);
        }

        .telemetry-item {
            padding: 16px 14px 16px 0;
        }

        .telemetry-item + .telemetry-item {
            padding-left: 18px;
            border-left: 1px solid var(--line);
        }

        .telemetry-label {
            display: block;
            font-family: var(--font-mono);
            font-size: 0.7rem;
            text-transform: uppercase;
            letter-spacing: 0.09em;
            color: var(--ink-muted);
            margin-bottom: 4px;
        }

        .telemetry-value {
            font-family: var(--font-mono);
            font-size: 0.92rem;
            font-weight: 600;
            color: var(--ink-primary);
        }

        /* 3D Stage */
        .stage-shell {
            position: relative;
            border-radius: var(--radius-lg);
            border: 1px solid var(--line-strong);
            background:
                radial-gradient(circle at 50% 42%, rgba(37, 99, 235, 0.16), transparent 64%),
                linear-gradient(180deg, rgba(18, 24, 36, 0.85), rgba(7, 9, 13, 0.95));
            overflow: hidden;
            aspect-ratio: 4 / 3.4;
            min-height: 410px;
            box-shadow: 0 30px 80px -28px rgba(0, 0, 0, 0.85), inset 0 1px 0 rgba(255, 255, 255, 0.08);
        }

        #desk-3d-canvas {
            position: absolute;
            inset: 0;
            width: 100%;
            height: 100%;
            display: block;
            cursor: grab;
        }

        #desk-3d-canvas:active {
            cursor: grabbing;
        }

        .stage-hud-top {
            position: absolute;
            top: 16px;
            left: 16px;
            right: 16px;
            display: flex;
            align-items: center;
            justify-content: space-between;
            pointer-events: none;
            z-index: 3;
        }

        .hud-badge {
            display: inline-flex;
            align-items: center;
            gap: 8px;
            padding: 6px 11px;
            border-radius: 6px;
            background: rgba(7, 9, 13, 0.72);
            border: 1px solid var(--line);
            backdrop-filter: blur(8px);
            font-family: var(--font-mono);
            font-size: 0.72rem;
            color: var(--ink-secondary);
        }

        .hud-badge strong {
            color: var(--ink-primary);
            font-weight: 600;
        }

        .stage-hud-bottom {
            position: absolute;
            bottom: 16px;
            left: 16px;
            right: 16px;
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 12px;
            z-index: 3;
        }

        .mode-switch {
            display: inline-flex;
            padding: 3px;
            border-radius: 8px;
            background: rgba(7, 9, 13, 0.82);
            border: 1px solid var(--line-strong);
            backdrop-filter: blur(8px);
        }

        .mode-btn {
            padding: 6px 12px;
            border-radius: 6px;
            font-family: var(--font-mono);
            font-size: 0.72rem;
            color: var(--ink-secondary);
            transition: background 0.18s ease, color 0.18s ease;
        }

        .mode-btn.is-active {
            background: var(--accent);
            color: #fff;
        }

        .stage-hint {
            font-family: var(--font-mono);
            font-size: 0.7rem;
            color: var(--ink-muted);
            background: rgba(7, 9, 13, 0.72);
            padding: 6px 10px;
            border-radius: 6px;
            border: 1px solid var(--line);
        }

        /* Section scaffolding */
        section.band {
            padding: 88px 0;
            border-top: 1px solid var(--line);
        }

        .section-head {
            display: flex;
            align-items: flex-end;
            justify-content: space-between;
            gap: 32px;
            margin-bottom: 48px;
            flex-wrap: wrap;
        }

        .section-head h2 {
            font-family: var(--font-display);
            font-weight: 700;
            font-size: clamp(1.9rem, 3.2vw, 2.75rem);
            line-height: 1.08;
            letter-spacing: -0.03em;
            max-width: 560px;
        }

        .section-head p {
            color: var(--ink-secondary);
            max-width: 420px;
            font-size: 0.98rem;
        }

        /* Asymmetric Bento Grid */
        .bento {
            display: grid;
            grid-template-columns: repeat(12, minmax(0, 1fr));
            gap: 18px;
        }

        .card {
            position: relative;
            padding: 32px;
            border-radius: var(--radius-md);
            border: 1px solid var(--line);
            background: linear-gradient(180deg, rgba(18, 24, 36, 0.58), rgba(13, 17, 24, 0.85));
            display: flex;
            flex-direction: column;
            justify-content: space-between;
            gap: 24px;
            transition: border-color 0.2s ease, transform 0.2s ease;
        }

        .card:hover {
            border-color: var(--line-strong);
            transform: translateY(-2px);
        }

        .span-7 { grid-column: span 7; }
        .span-5 { grid-column: span 5; }
        .span-12 { grid-column: span 12; }

        .card-index {
            font-family: var(--font-mono);
            font-size: 0.72rem;
            letter-spacing: 0.1em;
            text-transform: uppercase;
            color: var(--accent-bright);
            margin-bottom: 12px;
            display: inline-block;
        }

        .card h3 {
            font-family: var(--font-display);
            font-weight: 700;
            font-size: 1.42rem;
            letter-spacing: -0.02em;
            margin-bottom: 10px;
        }

        .card p {
            color: var(--ink-secondary);
            font-size: 0.94rem;
            line-height: 1.66;
        }

        .spec-row {
            display: flex;
            flex-wrap: wrap;
            gap: 8px;
            padding-top: 16px;
            border-top: 1px solid var(--line);
        }

        .spec-chip {
            font-family: var(--font-mono);
            font-size: 0.73rem;
            color: var(--ink-secondary);
            padding: 4px 10px;
            border-radius: 5px;
            border: 1px solid var(--line);
            background: rgba(7, 9, 13, 0.65);
        }

        /* 9-digit ID visual */
        .id-readout {
            display: flex;
            align-items: center;
            justify-content: space-between;
            padding: 16px 18px;
            border-radius: 10px;
            border: 1px solid var(--line-strong);
            background: rgba(7, 9, 13, 0.85);
            font-family: var(--font-mono);
        }

        .id-digits {
            font-size: 1.45rem;
            font-weight: 600;
            letter-spacing: 0.12em;
            color: var(--ink-primary);
        }

        .id-state {
            display: inline-flex;
            align-items: center;
            gap: 7px;
            font-size: 0.75rem;
            color: var(--signal-green);
        }

        /* Security Handshake Diagram */
        .security-panel {
            display: grid;
            grid-template-columns: minmax(0, 1fr) minmax(0, 1.15fr);
            gap: 40px;
            padding: 42px;
            border-radius: var(--radius-lg);
            border: 1px solid var(--line-strong);
            background:
                radial-gradient(circle at 85% 20%, rgba(37, 99, 235, 0.14), transparent 55%),
                var(--bg-panel);
        }

        .security-list {
            list-style: none;
            display: flex;
            flex-direction: column;
            gap: 18px;
        }

        .security-list li {
            display: grid;
            grid-template-columns: 28px 1fr;
            gap: 14px;
            align-items: start;
        }

        .sec-num {
            font-family: var(--font-mono);
            font-size: 0.76rem;
            color: var(--accent-bright);
            padding-top: 3px;
        }

        .security-list strong {
            display: block;
            font-size: 0.98rem;
            margin-bottom: 3px;
        }

        .security-list span {
            color: var(--ink-secondary);
            font-size: 0.89rem;
        }

        .wire-diagram {
            display: flex;
            flex-direction: column;
            justify-content: center;
            gap: 14px;
            padding: 26px;
            border-radius: var(--radius-md);
            border: 1px solid var(--line);
            background: rgba(7, 9, 13, 0.8);
            font-family: var(--font-mono);
            font-size: 0.78rem;
        }

        .wire-node {
            display: flex;
            align-items: center;
            justify-content: space-between;
            padding: 14px 16px;
            border-radius: 8px;
            border: 1px solid var(--line-strong);
            background: var(--bg-panel-elevated);
        }

        .wire-node.is-relay {
            border-style: dashed;
            border-color: rgba(255, 255, 255, 0.16);
            background: rgba(13, 17, 24, 0.55);
            color: var(--ink-secondary);
        }

        .wire-pipe {
            display: flex;
            align-items: center;
            gap: 10px;
            padding-left: 18px;
            color: var(--accent-bright);
            font-size: 0.72rem;
        }

        .wire-pipe::before {
            content: "";
            width: 2px;
            height: 22px;
            background: linear-gradient(180deg, var(--accent), var(--accent-bright));
        }

        /* Workflow steps */
        .steps {
            display: grid;
            grid-template-columns: repeat(3, minmax(0, 1fr));
            gap: 18px;
        }

        .step {
            padding: 28px;
            border-radius: var(--radius-md);
            border: 1px solid var(--line);
            background: rgba(13, 17, 24, 0.65);
        }

        .step-num {
            font-family: var(--font-mono);
            font-size: 0.78rem;
            color: var(--accent-bright);
            margin-bottom: 16px;
            display: block;
        }

        .step h3 {
            font-family: var(--font-display);
            font-size: 1.2rem;
            margin-bottom: 8px;
        }

        .step p {
            font-size: 0.9rem;
            color: var(--ink-secondary);
        }

        /* Bottom CTA */
        .cta-box {
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 32px;
            flex-wrap: wrap;
            padding: 46px;
            border-radius: var(--radius-lg);
            border: 1px solid rgba(79, 134, 255, 0.32);
            background:
                radial-gradient(ellipse 65% 120% at 95% 50%, rgba(37, 99, 235, 0.22), transparent 65%),
                var(--bg-panel);
        }

        .cta-box h2 {
            font-family: var(--font-display);
            font-size: clamp(1.75rem, 3vw, 2.4rem);
            letter-spacing: -0.03em;
            margin-bottom: 10px;
        }

        .cta-box p {
            color: var(--ink-secondary);
            max-width: 520px;
        }

        .cta-meta {
            margin-top: 12px;
            font-family: var(--font-mono);
            font-size: 0.75rem;
            color: var(--ink-muted);
        }

        /* Footer */
        footer {
            border-top: 1px solid var(--line);
            padding: 36px 0 48px;
            font-size: 0.84rem;
            color: var(--ink-muted);
        }

        .footer-inner {
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 20px;
            flex-wrap: wrap;
        }

        .footer-mono {
            font-family: var(--font-mono);
            font-size: 0.76rem;
        }

        /* Entrance animation */
        .reveal {
            opacity: 0;
            transform: translateY(16px);
            animation: revealUp 0.7s cubic-bezier(0.2, 0.8, 0.2, 1) forwards;
        }
        .reveal.d1 { animation-delay: 0.08s; }
        .reveal.d2 { animation-delay: 0.16s; }
        .reveal.d3 { animation-delay: 0.24s; }

        @keyframes revealUp {
            to { opacity: 1; transform: translateY(0); }
        }

        @media (prefers-reduced-motion: reduce) {
            .reveal { opacity: 1; transform: none; animation: none; }
            .status-dot { animation: none; }
        }

        @media (max-width: 980px) {
            .hero {
                grid-template-columns: 1fr;
                padding-top: 44px;
            }
            .stage-shell {
                min-height: 360px;
            }
            .span-7, .span-5 {
                grid-column: span 12;
            }
            .security-panel {
                grid-template-columns: 1fr;
                padding: 28px;
            }
            .steps {
                grid-template-columns: 1fr;
            }
            .nav-links {
                display: none;
            }
        }

        @media (max-width: 600px) {
            .container { padding: 0 18px; }
            .status-pill { display: none; }
            .telemetry-strip { grid-template-columns: 1fr; }
            .telemetry-item + .telemetry-item {
                padding-left: 0;
                border-left: 0;
                border-top: 1px solid var(--line);
            }
            .cta-box { padding: 28px; }
        }
    </style>
</head>
<body>
    <div class="nav-wrap">
        <div class="container">
            <header class="nav">
                <a href="#" class="brand" aria-label="ChuweyDesk home">
                    <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" fill="none" aria-hidden="true">
                        <rect x="3" y="5" width="18" height="14" rx="2.5" stroke="#4f86ff" stroke-width="2.4"/>
                        <rect x="11" y="13" width="18" height="14" rx="2.5" fill="#2563eb"/>
                    </svg>
                    <span>ChuweyDesk</span>
                </a>

                <nav class="nav-links" aria-label="Primary">
                    <a href="#architecture">Architecture</a>
                    <a href="#security">Security</a>
                    <a href="#how-it-works">Workflow</a>
                </nav>

                <div class="nav-right">
                    <span class="status-pill" title="Signaling server status">
                        <span class="status-dot" aria-hidden="true"></span>
                        <span>{{ $serverHost }}</span>
                    </span>
                    <a href="{{ $release ? $release['download_url'] : '#download' }}" class="btn btn-primary btn-sm">
                        Download
                    </a>
                </div>
            </header>
        </div>
    </div>

    <main>
        <div class="container">
            <section class="hero">
                <div>
                    <div class="eyebrow reveal">Self-Hosted Remote Desktop · Windows x64</div>
                    <h1 class="reveal d1">
                        Control any PC.<br>
                        <span class="muted-line">Own the wire.</span>
                    </h1>
                    <p class="hero-copy reveal d2">
                        ChuweyDesk connects Windows computers across any network with hardware-encoded H.264 over WebRTC, explicit per-session consent, and zero-knowledge unattended access — hosted entirely on your own server.
                    </p>
                    <div class="hero-actions reveal d2">
                        @if ($release)
                            <a href="{{ $release['download_url'] }}" class="btn btn-primary">
                                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" aria-hidden="true"><path d="M12 3v12m0 0 4-4m-4 4-4-4M4 19h16"/></svg>
                                Download v{{ $release['version'] }} for Windows
                            </a>
                        @else
                            <a href="#download" class="btn btn-primary">
                                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" aria-hidden="true"><path d="M12 3v12m0 0 4-4m-4 4-4-4M4 19h16"/></svg>
                                Get Windows Client
                            </a>
                        @endif
                        <a href="#architecture" class="btn btn-ghost">Inspect Architecture</a>
                    </div>

                    <div class="telemetry-strip reveal d3">
                        <div class="telemetry-item">
                            <span class="telemetry-label">Video Pipeline</span>
                            <span class="telemetry-value">MF H.264 · WebRTC</span>
                        </div>
                        <div class="telemetry-item">
                            <span class="telemetry-label">Transport</span>
                            <span class="telemetry-value">DTLS-SRTP · E2EE</span>
                        </div>
                        <div class="telemetry-item">
                            <span class="telemetry-label">Footprint</span>
                            <span class="telemetry-value">~4.3 MB Native</span>
                        </div>
                    </div>
                </div>

                <div class="stage-shell reveal d2" aria-label="Interactive 3D remote desktop connection visualization">
                    <canvas id="desk-3d-canvas"></canvas>

                    <div class="stage-hud-top">
                        <div class="hud-badge">
                            <span class="status-dot" aria-hidden="true"></span>
                            <strong id="hud-route-label">DIRECT P2P</strong>
                            <span id="hud-rtt">14 ms</span>
                        </div>
                        <div class="hud-badge">
                            <span>DTLS</span>
                            <strong>VERIFIED</strong>
                        </div>
                    </div>

                    <div class="stage-hud-bottom">
                        <div class="mode-switch" role="group" aria-label="Connection path simulation">
                            <button type="button" class="mode-btn is-active" data-mode="p2p">Direct P2P</button>
                            <button type="button" class="mode-btn" data-mode="relay">TURN Relay</button>
                        </div>
                        <span class="stage-hint">Drag to orbit 3D</span>
                    </div>
                </div>
            </section>
        </div>

        <section id="architecture" class="band">
            <div class="container">
                <div class="section-head">
                    <h2>Engineered like a native tool, not a browser wrapper.</h2>
                    <p>Built in Rust + Tauri on Windows with Direct3D capture, Media Foundation H.264 encoding, and a lean Laravel + Reverb signaling core.</p>
                </div>

                <div class="bento">
                    <article class="card span-7">
                        <div>
                            <span class="card-index">01 / Media Pipeline</span>
                            <h3>Hardware H.264 over WebRTC</h3>
                            <p>
                                Captures the Windows desktop via DXGI Desktop Duplication, converts to NV12, and encodes with Windows Media Foundation. Streams directly peer-to-peer whenever NAT allows, with seamless fallback to your self-hosted coturn TURN relay on restrictive networks.
                            </p>
                        </div>
                        <div class="spec-row">
                            <span class="spec-chip">DXGI Capture</span>
                            <span class="spec-chip">Media Foundation H.264</span>
                            <span class="spec-chip">Multi-Monitor Picker</span>
                            <span class="spec-chip">UDP + TCP TURN</span>
                        </div>
                    </article>

                    <article class="card span-5">
                        <div>
                            <span class="card-index">02 / Identity</span>
                            <h3>9-Digit ID. Zero accounts.</h3>
                            <p>
                                Each installation generates a random cryptographic UUID stored in Windows Credential Manager and receives a clean 9-digit ChuweyDesk ID. No sign-ups, no cloud directory lock-in.
                            </p>
                        </div>
                        <div class="id-readout" aria-label="Example 9-digit ChuweyDesk ID">
                            <span class="id-digits">733 308 937</span>
                            <span class="id-state">
                                <span class="status-dot" aria-hidden="true"></span>
                                Online
                            </span>
                        </div>
                    </article>

                    <article class="card span-5">
                        <div>
                            <span class="card-index">03 / Consent</span>
                            <h3>Per-session permissions</h3>
                            <p>
                                Every attended request pops up with the caller's device name and ID. Grant view-only, mouse-only, or full keyboard + mouse control — and kill the session instantly from the always-visible host banner.
                            </p>
                        </div>
                        <div class="spec-row">
                            <span class="spec-chip">View Only</span>
                            <span class="spec-chip">Mouse Toggle</span>
                            <span class="spec-chip">Keyboard Toggle</span>
                        </div>
                    </article>

                    <article class="card span-7">
                        <div>
                            <span class="card-index">04 / Always Reachable</span>
                            <h3>Unattended access in the system tray</h3>
                            <p>
                                Enable unattended access on your own machines with a local Argon2id password verifier. ChuweyDesk starts silently at Windows sign-in, stays resident in the system tray when closed, and locks out after 3 wrong attempts — while still alerting anyone at the screen.
                            </p>
                        </div>
                        <div class="spec-row">
                            <span class="spec-chip">Argon2id Verifier</span>
                            <span class="spec-chip">Device ID Allow-List</span>
                            <span class="spec-chip">System Tray Resident</span>
                            <span class="spec-chip">Signed Auto-Updates</span>
                        </div>
                    </article>
                </div>
            </div>
        </section>

        <section id="security" class="band">
            <div class="container">
                <div class="security-panel">
                    <div>
                        <span class="card-index">Zero-Knowledge Architecture</span>
                        <h2 style="font-family: var(--font-display); font-size: clamp(1.7rem, 2.8vw, 2.3rem); line-height: 1.1; letter-spacing: -0.03em; margin-bottom: 24px;">
                            Your server routes the handshake — never your screen or passwords.
                        </h2>
                        <ul class="security-list">
                            <li>
                                <span class="sec-num">01</span>
                                <div>
                                    <strong>DTLS-SRTP End-to-End Media</strong>
                                    <span>Video frames and remote mouse/keyboard events travel encrypted directly between host and viewer.</span>
                                </div>
                            </li>
                            <li>
                                <span class="sec-num">02</span>
                                <div>
                                    <strong>Fingerprint-Bound Unattended Auth</strong>
                                    <span>The password never leaves the PC. Challenge-response proofs bind to both peers' DTLS certificate fingerprints, defeating relay MitM attacks.</span>
                                </div>
                            </li>
                            <li>
                                <span class="sec-num">03</span>
                                <div>
                                    <strong>Short-Lived Per-Session TURN Tokens</strong>
                                    <span>HMAC-SHA1 coturn credentials expire automatically and block all private/internal RFC1918 peer targets.</span>
                                </div>
                            </li>
                        </ul>
                    </div>

                    <div class="wire-diagram" aria-label="Encrypted connection flow diagram">
                        <div class="wire-node">
                            <span>VIEWER PC</span>
                            <span style="color: var(--signal-green);">DTLS Key A</span>
                        </div>
                        <div class="wire-pipe">SDP + ICE via WSS ({{ $serverHost }})</div>
                        <div class="wire-node is-relay">
                            <span>SIGNALING / TURN</span>
                            <span>0 pixels · 0 passwords</span>
                        </div>
                        <div class="wire-pipe">HMAC-SHA256(nonce ‖ fp_A ‖ fp_B) over DataChannel</div>
                        <div class="wire-node">
                            <span>HOST PC</span>
                            <span style="color: var(--accent-bright);">DTLS Key B · Tray Active</span>
                        </div>
                    </div>
                </div>
            </div>
        </section>

        <section id="how-it-works" class="band">
            <div class="container">
                <div class="section-head">
                    <h2>Online in under sixty seconds.</h2>
                    <p>No admin rights required to install. No firewall reconfiguration on client PCs.</p>
                </div>

                <div class="steps">
                    <div class="step">
                        <span class="step-num">STEP 01</span>
                        <h3>Install on both Windows PCs</h3>
                        <p>Run the signed ~4.3 MB NSIS installer. ChuweyDesk installs per-user and immediately registers with {{ $serverHost }}.</p>
                    </div>
                    <div class="step">
                        <span class="step-num">STEP 02</span>
                        <h3>Enter the 9-digit ID</h3>
                        <p>Type the remote PC's ID and click Connect — either request live approval or authenticate with your unattended password.</p>
                    </div>
                    <div class="step">
                        <span class="step-num">STEP 03</span>
                        <h3>Control with native speed</h3>
                        <p>Switch monitors, toggle fit/original/fullscreen view, and inspect live bitrate, FPS, RTT, and direct/relay path right in the toolbar.</p>
                    </div>
                </div>
            </div>
        </section>

        <section id="download" class="band">
            <div class="container">
                <div class="cta-box">
                    <div>
                        <h2>Ready to connect?</h2>
                        <p>
                            Install ChuweyDesk on Windows 10 or 11 (x64) to connect through <strong>{{ $serverHost }}</strong>.
                        </p>
                        <div class="cta-meta">
                            @if ($release)
                                Latest published release: v{{ $release['version'] }} ({{ $release['file'] }}) · Minisign verified
                            @else
                                Pre-configured for https://{{ $serverHost }} · Signed NSIS installer
                            @endif
                        </div>
                    </div>

                    <div>
                        @if ($release)
                            <a href="{{ $release['download_url'] }}" class="btn btn-primary">
                                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" aria-hidden="true"><path d="M12 3v12m0 0 4-4m-4 4-4-4M4 19h16"/></svg>
                                Download v{{ $release['version'] }} (.exe)
                            </a>
                        @else
                            <a href="/up" class="btn btn-ghost" target="_blank" rel="noopener">
                                Check Server Health (/up)
                            </a>
                        @endif
                    </div>
                </div>
            </div>
        </section>
    </main>

    <footer>
        <div class="container footer-inner">
            <div class="brand" style="font-size: 0.96rem;">
                <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" fill="none" style="width: 20px; height: 20px;" aria-hidden="true">
                    <rect x="3" y="5" width="18" height="14" rx="2.5" stroke="#4f86ff" stroke-width="2.4"/>
                    <rect x="11" y="13" width="18" height="14" rx="2.5" fill="#2563eb"/>
                </svg>
                <span>ChuweyDesk</span>
            </div>
            <div class="footer-mono">
                {{ $serverHost }} · WebRTC H.264 · Self-Hosted Remote Desktop
            </div>
        </div>
    </footer>

    <script type="module">
        import * as THREE from 'https://cdn.jsdelivr.net/npm/three@0.170.0/build/three.module.js';

        const canvas = document.getElementById('desk-3d-canvas');
        const shell = canvas?.parentElement;
        if (!canvas || !shell) throw new Error('3D stage missing');

        const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: 'high-performance' });
        renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
        renderer.toneMapping = THREE.ACESFilmicToneMapping;
        renderer.toneMappingExposure = 1.15;

        const scene = new THREE.Scene();

        const camera = new THREE.PerspectiveCamera(38, 1, 0.1, 100);
        camera.position.set(0, 2.35, 8.1);
        camera.lookAt(0, 0.25, 0);

        // Lighting: cool rim + crisp key + subtle emerald telemetry fill
        scene.add(new THREE.AmbientLight(0x8aa8d8, 0.55));
        const keyLight = new THREE.DirectionalLight(0xffffff, 1.5);
        keyLight.position.set(5, 8, 6);
        scene.add(keyLight);

        const blueRim = new THREE.PointLight(0x2563eb, 8, 18);
        blueRim.position.set(-4.5, 2.5, 2.5);
        scene.add(blueRim);

        const greenFill = new THREE.PointLight(0x10b981, 4.5, 16);
        greenFill.position.set(4.5, 1.5, 3);
        scene.add(greenFill);

        // Root group for smooth drag/pointer orbit
        const rig = new THREE.Group();
        scene.add(rig);

        // Architectural floor grid
        const grid = new THREE.GridHelper(18, 26, 0x2563eb, 0x182236);
        grid.position.y = -1.55;
        grid.material.opacity = 0.32;
        grid.material.transparent = true;
        rig.add(grid);

        // Helper to build a sleek 3D desktop monitor with live procedural screen texture
        function createScreenTexture(label, accentHex, idText) {
            const c = document.createElement('canvas');
            c.width = 512;
            c.height = 320;
            const ctx = c.getContext('2d');

            const grad = ctx.createLinearGradient(0, 0, 512, 320);
            grad.addColorStop(0, '#0c1322');
            grad.addColorStop(1, '#070b12');
            ctx.fillStyle = grad;
            ctx.fillRect(0, 0, 512, 320);

            // Top bar
            ctx.fillStyle = 'rgba(255,255,255,0.06)';
            ctx.fillRect(0, 0, 512, 36);
            ctx.fillStyle = accentHex;
            ctx.beginPath();
            ctx.arc(22, 18, 5, 0, Math.PI * 2);
            ctx.fill();

            ctx.fillStyle = '#e2e8f0';
            ctx.font = '600 14px monospace';
            ctx.fillText(label, 38, 23);
            ctx.fillStyle = '#64748b';
            ctx.fillText(idText, 385, 23);

            // Mock app window panels
            ctx.strokeStyle = 'rgba(255,255,255,0.12)';
            ctx.lineWidth = 1.5;
            ctx.fillStyle = 'rgba(37, 99, 235, 0.14)';
            ctx.fillRect(26, 58, 200, 128);
            ctx.strokeRect(26, 58, 200, 128);

            ctx.fillStyle = 'rgba(255,255,255,0.05)';
            ctx.fillRect(246, 58, 240, 224);
            ctx.strokeRect(246, 58, 240, 224);

            ctx.fillStyle = 'rgba(16, 185, 129, 0.14)';
            ctx.fillRect(26, 204, 200, 78);
            ctx.strokeRect(26, 204, 200, 78);

            // Code / telemetry bars
            for (let i = 0; i < 6; i++) {
                ctx.fillStyle = i === 0 ? accentHex : 'rgba(226,232,240,0.22)';
                ctx.fillRect(264, 82 + i * 28, 120 + ((i * 47) % 85), 8);
            }

            const tex = new THREE.CanvasTexture(c);
            tex.colorSpace = THREE.SRGBColorSpace;
            return tex;
        }

        function createMonitor(x, rotY, label, accentHex, idText) {
            const g = new THREE.Group();
            g.position.set(x, 0.05, 0);
            g.rotation.y = rotY;

            const chassisMat = new THREE.MeshStandardMaterial({
                color: 0x131a27,
                metalness: 0.72,
                roughness: 0.28,
            });

            // Outer bezel
            const body = new THREE.Mesh(new THREE.BoxGeometry(2.75, 1.78, 0.14), chassisMat);
            g.add(body);

            // Glowing edge trim
            const trim = new THREE.LineSegments(
                new THREE.EdgesGeometry(new THREE.BoxGeometry(2.77, 1.80, 0.15)),
                new THREE.LineBasicMaterial({ color: accentHex, transparent: true, opacity: 0.55 })
            );
            g.add(trim);

            // Display plane
            const screenMat = new THREE.MeshStandardMaterial({
                map: createScreenTexture(label, accentHex, idText),
                emissive: new THREE.Color(accentHex),
                emissiveIntensity: 0.14,
                roughness: 0.2,
                metalness: 0.1,
            });
            const screen = new THREE.Mesh(new THREE.PlaneGeometry(2.55, 1.58), screenMat);
            screen.position.z = 0.075;
            g.add(screen);

            // Stand neck + base
            const neck = new THREE.Mesh(new THREE.BoxGeometry(0.28, 0.75, 0.1), chassisMat);
            neck.position.set(0, -1.2, -0.05);
            g.add(neck);

            const base = new THREE.Mesh(new THREE.BoxGeometry(1.15, 0.07, 0.68), chassisMat);
            base.position.set(0, -1.56, 0.06);
            g.add(base);

            return g;
        }

        const viewerPC = createMonitor(-2.25, 0.34, 'VIEWER · PC1', '#4f86ff', '482 913 075');
        const hostPC = createMonitor(2.25, -0.34, 'HOST · PC2', '#10b981', '733 308 937');
        rig.add(viewerPC);
        rig.add(hostPC);

        // Central TURN Relay Node (shown prominently in Relay mode, subtle wireframe in P2P)
        const relayGroup = new THREE.Group();
        relayGroup.position.set(0, 1.45, -1.2);
        const relayCore = new THREE.Mesh(
            new THREE.OctahedronGeometry(0.42, 0),
            new THREE.MeshStandardMaterial({
                color: 0x2563eb,
                emissive: 0x2563eb,
                emissiveIntensity: 0.75,
                metalness: 0.5,
                roughness: 0.2,
                wireframe: true,
            })
        );
        const relayHalo = new THREE.Mesh(
            new THREE.TorusGeometry(0.68, 0.015, 12, 48),
            new THREE.MeshBasicMaterial({ color: 0x4f86ff, transparent: true, opacity: 0.35 })
        );
        relayHalo.rotation.x = Math.PI * 0.45;
        relayGroup.add(relayCore, relayHalo);
        rig.add(relayGroup);

        // Connection curves: Direct P2P vs TURN Relay
        const p2pCurve = new THREE.QuadraticBezierCurve3(
            new THREE.Vector3(-1.35, 0.15, 0.35),
            new THREE.Vector3(0, 0.85, 1.25),
            new THREE.Vector3(1.35, 0.15, 0.35)
        );
        const relayCurveA = new THREE.QuadraticBezierCurve3(
            new THREE.Vector3(-1.35, 0.25, 0.2),
            new THREE.Vector3(-0.9, 1.35, -0.45),
            new THREE.Vector3(0, 1.45, -1.2)
        );
        const relayCurveB = new THREE.QuadraticBezierCurve3(
            new THREE.Vector3(0, 1.45, -1.2),
            new THREE.Vector3(0.9, 1.35, -0.45),
            new THREE.Vector3(1.35, 0.25, 0.2)
        );

        function buildTube(curve, color, opacity) {
            return new THREE.Mesh(
                new THREE.TubeGeometry(curve, 48, 0.022, 8, false),
                new THREE.MeshBasicMaterial({ color, transparent: true, opacity })
            );
        }

        const p2pTube = buildTube(p2pCurve, 0x4f86ff, 0.85);
        const relayTubeA = buildTube(relayCurveA, 0xf59e0b, 0.75);
        const relayTubeB = buildTube(relayCurveB, 0xf59e0b, 0.75);
        rig.add(p2pTube, relayTubeA, relayTubeB);

        // Animated data packets traveling along the active link
        const packets = [];
        const packetGeo = new THREE.SphereGeometry(0.068, 14, 14);
        for (let i = 0; i < 8; i++) {
            const mat = new THREE.MeshBasicMaterial({ color: i % 2 === 0 ? 0x93c5fd : 0x34d399 });
            const mesh = new THREE.Mesh(packetGeo, mat);
            rig.add(mesh);
            packets.push({ mesh, offset: i / 8, dir: i % 2 === 0 ? 1 : -1 });
        }

        // Mode state (Direct P2P vs TURN Relay)
        let mode = 'p2p';
        const routeLabel = document.getElementById('hud-route-label');
        const rttLabel = document.getElementById('hud-rtt');

        function setMode(next) {
            mode = next;
            const isP2P = mode === 'p2p';
            p2pTube.visible = isP2P;
            relayTubeA.visible = !isP2P;
            relayTubeB.visible = !isP2P;
            relayCore.material.color.setHex(isP2P ? 0x2563eb : 0xf59e0b);
            relayCore.material.emissive.setHex(isP2P ? 0x2563eb : 0xf59e0b);
            relayCore.material.opacity = isP2P ? 0.35 : 1;
            relayCore.material.transparent = isP2P;
            relayHalo.material.color.setHex(isP2P ? 0x4f86ff : 0xf59e0b);
            if (routeLabel) routeLabel.textContent = isP2P ? 'DIRECT P2P' : 'TURN RELAY';
            if (rttLabel) rttLabel.textContent = isP2P ? '14 ms' : '38 ms';
            document.querySelectorAll('.mode-btn').forEach((btn) => {
                btn.classList.toggle('is-active', btn.dataset.mode === mode);
            });
        }
        setMode('p2p');

        document.querySelectorAll('.mode-btn').forEach((btn) => {
            btn.addEventListener('click', () => setMode(btn.dataset.mode));
        });

        // Interactive pointer drag & subtle parallax
        let targetRotY = 0;
        let targetRotX = 0.04;
        let dragging = false;
        let lastX = 0;
        let lastY = 0;

        canvas.addEventListener('pointerdown', (e) => {
            dragging = true;
            lastX = e.clientX;
            lastY = e.clientY;
            canvas.setPointerCapture(e.pointerId);
        });
        canvas.addEventListener('pointerup', () => { dragging = false; });
        canvas.addEventListener('pointercancel', () => { dragging = false; });
        canvas.addEventListener('pointermove', (e) => {
            if (dragging) {
                targetRotY += (e.clientX - lastX) * 0.0065;
                targetRotX = Math.max(-0.35, Math.min(0.45, targetRotX + (e.clientY - lastY) * 0.005));
                lastX = e.clientX;
                lastY = e.clientY;
            }
        });

        function resize() {
            const rect = shell.getBoundingClientRect();
            const w = Math.max(1, Math.floor(rect.width));
            const h = Math.max(1, Math.floor(rect.height));
            renderer.setSize(w, h, false);
            camera.aspect = w / h;
            camera.updateProjectionMatrix();
        }
        resize();
        new ResizeObserver(resize).observe(shell);

        const clock = new THREE.Clock();
        const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

        function animate() {
            requestAnimationFrame(animate);
            const t = clock.getElapsedTime();

            if (!reducedMotion) {
                rig.rotation.y += ((targetRotY + Math.sin(t * 0.35) * 0.08) - rig.rotation.y) * 0.06;
                rig.rotation.x += (targetRotX - rig.rotation.x) * 0.06;
                viewerPC.position.y = 0.05 + Math.sin(t * 1.1) * 0.05;
                hostPC.position.y = 0.05 + Math.sin(t * 1.1 + 1.4) * 0.05;
                relayCore.rotation.y = t * 0.9;
                relayCore.rotation.x = t * 0.45;
                relayHalo.rotation.z = -t * 0.5;
            }

            const speed = mode === 'p2p' ? 0.36 : 0.28;
            for (const p of packets) {
                let u = (p.offset + t * speed * p.dir) % 1;
                if (u < 0) u += 1;
                if (mode === 'p2p') {
                    p.mesh.position.copy(p2pCurve.getPoint(u));
                } else if (u < 0.5) {
                    p.mesh.position.copy(relayCurveA.getPoint(u * 2));
                } else {
                    p.mesh.position.copy(relayCurveB.getPoint((u - 0.5) * 2));
                }
            }

            renderer.render(scene, camera);
        }
        animate();
    </script>
</body>
</html>
