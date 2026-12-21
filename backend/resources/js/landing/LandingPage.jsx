import React, { useState } from 'react';
import {
    ArrowRight,
    Check,
    Cpu,
    Download,
    Eye,
    Globe,
    KeyRound,
    Keyboard,
    Laptop,
    Layers,
    Lock,
    Menu,
    Monitor,
    MousePointer2,
    Server,
    ShieldCheck,
    X,
    Zap,
} from 'lucide-react';
import Hero3DStage from './Hero3DStage';

const METRICS = [
    { value: '< 20 ms', label: 'Hardware H.264 Encode', sub: 'Windows Media Foundation' },
    { value: '4.3 MB', label: 'Native Windows Client', sub: 'Rust + Tauri · Zero bloat' },
    { value: '9-Digit', label: 'Instant Device ID', sub: 'No account required' },
    { value: '100%', label: 'Self-Hosted Sovereignty', sub: 'Your server · Your TURN' },
];

const FEATURES = [
    {
        icon: Zap,
        tag: 'PERFORMANCE',
        title: 'Low-Latency Hardware H.264 over WebRTC',
        description:
            'Captures the Windows desktop through DXGI Desktop Duplication, converts to NV12, and encodes natively on your GPU via Windows Media Foundation for fluid 60 fps remote sessions.',
        specs: ['DXGI Capture', 'Media Foundation H.264', 'Adaptive Bitrate', 'Multi-Monitor Switcher'],
    },
    {
        icon: ShieldCheck,
        tag: 'CONSENT & CONTROL',
        title: 'Granular Per-Session Permissions',
        description:
            'Every attended connection displays the caller’s device name and 9-digit ID before anything is shared. Independently toggle view-only, mouse, and keyboard — and terminate instantly from the host banner.',
        specs: ['View-Only Mode', 'Mouse Toggle', 'Keyboard Toggle', 'Live Host Banner'],
    },
    {
        icon: KeyRound,
        tag: 'ALWAYS REACHABLE',
        title: 'Zero-Knowledge Unattended Access',
        description:
            'Support your own PCs anytime. ChuweyDesk stores an Argon2id password verifier locally in Windows Credential Manager, runs silently in the system tray when closed, and starts automatically on login.',
        specs: ['System Tray Resident', 'Auto-Start at Login', 'Device ID Allow-List', '3-Attempt Lockout'],
    },
    {
        icon: Globe,
        tag: 'ANY NETWORK',
        title: 'Direct P2P with Automatic TURN Fallback',
        description:
            'Connects directly peer-to-peer across different networks via ICE/STUN whenever NAT permits, and seamlessly relays through your self-hosted coturn server on strict corporate firewalls.',
        specs: ['ICE / STUN Discovery', 'UDP & TCP TURN Relay', 'Short-Lived HMAC Tokens', 'No Port Forwarding on PCs'],
    },
];

const SOLUTIONS = {
    support: {
        label: 'IT Support',
        eyebrow: 'INSTANT HELP DESK',
        title: 'Resolve issues in seconds without admin installs.',
        description:
            'Send the lightweight 4.3 MB per-user installer to any Windows 10 or 11 user. They read you their 9-digit ID, approve the permission prompt, and you’re immediately looking at their desktop.',
        bullets: [
            'Per-user NSIS installer needs no Windows administrator rights',
            'Caller identity & permission checkboxes shown clearly before session starts',
            'Multi-monitor picker and Fit / Original / Fullscreen viewport controls',
            'Session history log on both endpoints for clean accountability',
        ],
        preview: {
            mode: 'Attended Request',
            device: 'Finance-Laptop-04',
            id: '482 913 075',
            perms: ['Screen View', 'Mouse Control', 'Keyboard Control'],
        },
    },
    work: {
        label: 'Remote Work',
        eyebrow: 'WORK FROM ANYWHERE',
        title: 'Your office workstation, responsive from any network.',
        description:
            'Leave ChuweyDesk running in the system tray at the office with unattended access enabled. Connect from home or on the road with hardware-accelerated H.264 smoothness.',
        bullets: [
            'Closes to the Windows system tray automatically when unattended access is on',
            'Starts silently in the background when Windows signs in',
            'Live toolbar telemetry showing FPS, kbit/s, RTT, packet loss, and direct/relay status',
            'Clean key release on disconnect so modifier keys never get stuck',
        ],
        preview: {
            mode: 'Unattended Ready',
            device: 'Workstation-Studio',
            id: '733 308 937',
            perms: ['Tray Active', 'Auto-Start On', 'Allow-List Locked'],
        },
    },
    fleet: {
        label: 'Self-Hosted Teams',
        eyebrow: 'FULL INFRASTRUCTURE OWNERSHIP',
        title: 'Keep every handshake and relay on your own Ubuntu server.',
        description:
            'Unlike third-party cloud remote tools, ChuweyDesk deploys cleanly via Docker Compose on your own VPS. Your signaling, database, Redis, and TURN relay stay 100% under your control.',
        bullets: [
            'Single Docker Compose stack: FrankenPHP API, Reverb WebSockets, MySQL, Redis, coturn',
            'Ed25519 / Minisign signed in-app auto-updates served from your own server',
            'No per-seat cloud SaaS subscriptions or external session telemetry',
            'RFC1918 private peer blocking built into coturn by default',
        ],
        preview: {
            mode: 'Self-Hosted Stack',
            device: 'Ubuntu 24.04 · Docker',
            id: 'HTTPS + WSS + TURN',
            perms: ['DTLS-SRTP', 'Minisign Updates', 'Zero 3rd-Party Cloud'],
        },
    },
};

function BrandMark({ className = 'h-7 w-7' }) {
    return (
        <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" fill="none" className={className} aria-hidden="true">
            <rect x="3" y="5" width="18" height="14" rx="2.5" stroke="#2563eb" strokeWidth="2.6" />
            <rect x="11" y="13" width="18" height="14" rx="2.5" fill="#2563eb" />
        </svg>
    );
}

function formatFileSize(bytes) {
    if (!bytes || bytes <= 0) return '~4.3 MB';
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export default function LandingPage({ appName = 'ChuweyDesk', serverHost = 'chuweydesk.chuweydev.io', release = null }) {
    const [activeSolution, setActiveSolution] = useState('support');
    const [mobileMenuOpen, setMobileMenuOpen] = useState(false);

    const downloadHref = release?.download_url ?? '#download';
    const downloadName = release?.file ?? undefined;
    const sizeLabel = formatFileSize(release?.size_bytes);
    const solution = SOLUTIONS[activeSolution];

    return (
        <div className="min-h-screen bg-white text-[#0b1120]">
            {/* Sticky Navigation */}
            <header className="sticky top-0 z-50 border-b border-slate-200/80 bg-white/88 backdrop-blur-md">
                <div className="mx-auto flex h-[74px] max-w-7xl items-center justify-between px-6 lg:px-8">
                    <a href="#" className="inline-flex items-center gap-2.5">
                        <BrandMark className="h-7 w-7" />
                        <span className="font-display text-xl font-extrabold tracking-tight text-[#0b1120]">
                            {appName}
                        </span>
                    </a>

                    <nav className="hidden items-center gap-8 text-[15px] font-medium text-slate-600 md:flex" aria-label="Primary">
                        <a href="#features" className="transition hover:text-[#2563eb]">
                            Features
                        </a>
                        <a href="#solutions" className="transition hover:text-[#2563eb]">
                            Solutions
                        </a>
                        <a href="#security" className="transition hover:text-[#2563eb]">
                            Security
                        </a>
                        <a href="#self-hosted" className="transition hover:text-[#2563eb]">
                            Self-Hosted
                        </a>
                    </nav>

                    <div className="hidden items-center gap-3 md:flex">
                        <span
                            className="inline-flex items-center gap-2 rounded-full border border-slate-200 bg-slate-50 px-3 py-1.5 font-mono text-xs text-slate-600"
                            title="Connected ChuweyDesk signaling host"
                        >
                            <span className="cd-pulse h-2 w-2 rounded-full bg-emerald-500" />
                            <span>{serverHost}</span>
                        </span>
                        <a
                            href={downloadHref}
                            download={downloadName}
                            className="inline-flex items-center gap-2 rounded-lg bg-[#2563eb] px-4 py-2.5 text-sm font-semibold text-white shadow-[0_8px_20px_-6px_rgba(37,99,235,0.55)] transition hover:-translate-y-0.5 hover:bg-[#1d4ed8]"
                        >
                            <Download className="h-4 w-4" />
                            Download Free
                        </a>
                    </div>

                    <button
                        type="button"
                        onClick={() => setMobileMenuOpen((v) => !v)}
                        className="inline-flex items-center justify-center rounded-lg border border-slate-200 p-2 text-slate-700 md:hidden"
                        aria-label="Toggle navigation"
                    >
                        {mobileMenuOpen ? <X className="h-5 w-5" /> : <Menu className="h-5 w-5" />}
                    </button>
                </div>

                {mobileMenuOpen && (
                    <div className="border-t border-slate-200 bg-white px-6 py-4 md:hidden">
                        <div className="flex flex-col gap-3 text-sm font-medium text-slate-700">
                            <a href="#features" onClick={() => setMobileMenuOpen(false)}>Features</a>
                            <a href="#solutions" onClick={() => setMobileMenuOpen(false)}>Solutions</a>
                            <a href="#security" onClick={() => setMobileMenuOpen(false)}>Security</a>
                            <a href="#self-hosted" onClick={() => setMobileMenuOpen(false)}>Self-Hosted</a>
                            <a
                                href={downloadHref}
                                download={downloadName}
                                onClick={() => setMobileMenuOpen(false)}
                                className="mt-2 inline-flex items-center justify-center gap-2 rounded-lg bg-[#2563eb] px-4 py-2.5 font-semibold text-white"
                            >
                                <Download className="h-4 w-4" />
                                Download for Windows
                            </a>
                        </div>
                    </div>
                )}
            </header>

            <main>
                {/* Hero Section — AnyDesk clarity + elevated 3D interactive stage */}
                <section className="bg-tech-grid-light relative overflow-hidden border-b border-slate-200/80">
                    <div
                        className="pointer-events-none absolute inset-0"
                        style={{
                            background:
                                'radial-gradient(ellipse 65% 55% at 80% 15%, rgba(37, 99, 235, 0.08), transparent 65%)',
                        }}
                    />
                    <div className="relative mx-auto grid max-w-7xl items-center gap-12 px-6 py-16 lg:grid-cols-[1.02fr_1fr] lg:px-8 lg:py-24">
                        <div>
                            <div className="mb-6 inline-flex items-center gap-2.5 rounded-full border border-blue-200 bg-blue-50/90 px-3.5 py-1.5 font-mono text-xs font-medium tracking-wide text-[#1d4ed8]">
                                <span className="h-1.5 w-1.5 rounded-full bg-[#2563eb]" />
                                SELF-HOSTED REMOTE DESKTOP · WINDOWS 10 &amp; 11
                            </div>

                            <h1 className="font-display text-4xl font-extrabold tracking-[-0.035em] text-[#0b1120] sm:text-5xl lg:text-[3.75rem] lg:leading-[1.03]">
                                Remote access.
                                <br />
                                <span className="text-[#2563eb]">Fast. Secure.</span> Yours.
                            </h1>

                            <p className="mt-6 max-w-xl text-lg leading-relaxed text-slate-600">
                                Access and control any Windows computer across any network with hardware-accelerated H.264
                                over WebRTC, granular per-session permissions, and zero-knowledge unattended access —
                                powered by your own server.
                            </p>

                            <div className="mt-9 flex flex-wrap items-center gap-4">
                                <a
                                    href={downloadHref}
                                    download={downloadName}
                                    className="inline-flex items-center gap-2.5 rounded-xl bg-[#2563eb] px-7 py-4 text-base font-semibold text-white shadow-[0_14px_30px_-10px_rgba(37,99,235,0.65)] transition hover:-translate-y-0.5 hover:bg-[#1d4ed8]"
                                >
                                    <Download className="h-5 w-5" />
                                    {release ? `Download v${release.version} for Windows` : 'Download for Windows'}
                                </a>
                                <a
                                    href="#features"
                                    className="inline-flex items-center gap-2 rounded-xl border border-slate-300 bg-white px-6 py-4 text-base font-semibold text-slate-800 transition hover:border-slate-400 hover:bg-slate-50"
                                >
                                    Explore Features
                                    <ArrowRight className="h-4 w-4" />
                                </a>
                            </div>

                            <div className="mt-7 flex flex-wrap items-center gap-x-6 gap-y-2 font-mono text-xs text-slate-500">
                                <span className="inline-flex items-center gap-1.5">
                                    <Check className="h-3.5 w-3.5 text-emerald-600" />
                                    Windows 10 / 11 (x64)
                                </span>
                                <span className="inline-flex items-center gap-1.5">
                                    <Check className="h-3.5 w-3.5 text-emerald-600" />
                                    {sizeLabel} Signed Installer
                                </span>
                                <span className="inline-flex items-center gap-1.5">
                                    <Check className="h-3.5 w-3.5 text-emerald-600" />
                                    No Admin Rights Needed
                                </span>
                            </div>
                        </div>

                        <div>
                            <Hero3DStage />
                        </div>
                    </div>
                </section>

                {/* Metrics / Trust Bar (AnyDesk signature bold numbers strip) */}
                <section className="border-b border-slate-200 bg-[#f4f7fb]">
                    <div className="mx-auto grid max-w-7xl grid-cols-2 divide-y divide-slate-200 px-6 lg:grid-cols-4 lg:divide-x lg:divide-y-0 lg:px-8">
                        {METRICS.map((item) => (
                            <div key={item.label} className="px-4 py-8 lg:px-7">
                                <div className="font-display text-3xl font-extrabold tracking-tight text-[#0b1120] lg:text-4xl">
                                    {item.value}
                                </div>
                                <div className="mt-1.5 text-sm font-semibold text-slate-800">{item.label}</div>
                                <div className="mt-0.5 font-mono text-xs text-slate-500">{item.sub}</div>
                            </div>
                        ))}
                    </div>
                </section>

                {/* Core Technology & Features Grid */}
                <section id="features" className="py-20 lg:py-28">
                    <div className="mx-auto max-w-7xl px-6 lg:px-8">
                        <div className="max-w-2xl">
                            <p className="font-mono text-xs font-semibold tracking-[0.14em] text-[#2563eb] uppercase">
                                CORE ARCHITECTURE
                            </p>
                            <h2 className="font-display mt-3 text-3xl font-extrabold tracking-tight text-[#0b1120] sm:text-4xl">
                                Built native for speed, engineered for trust.
                            </h2>
                            <p className="mt-4 text-base leading-relaxed text-slate-600">
                                Every layer — from Direct3D screen capture to DTLS-encrypted WebRTC channels — is tuned
                                for crisp visuals and immediate input responsiveness.
                            </p>
                        </div>

                        <div className="mt-14 grid gap-6 md:grid-cols-2">
                            {FEATURES.map((feature) => {
                                const Icon = feature.icon;
                                return (
                                    <article
                                        key={feature.title}
                                        className="group flex flex-col justify-between rounded-2xl border border-slate-200 bg-white p-8 shadow-[0_4px_24px_-12px_rgba(15,23,42,0.08)] transition hover:-translate-y-1 hover:border-blue-300 hover:shadow-[0_18px_40px_-18px_rgba(37,99,235,0.2)]"
                                    >
                                        <div>
                                            <div className="flex items-center justify-between">
                                                <span className="inline-flex h-12 w-12 items-center justify-center rounded-xl bg-blue-50 text-[#2563eb] transition group-hover:bg-[#2563eb] group-hover:text-white">
                                                    <Icon className="h-6 w-6" />
                                                </span>
                                                <span className="font-mono text-[11px] font-semibold tracking-[0.12em] text-slate-400">
                                                    {feature.tag}
                                                </span>
                                            </div>
                                            <h3 className="font-display mt-6 text-xl font-bold tracking-tight text-[#0b1120]">
                                                {feature.title}
                                            </h3>
                                            <p className="mt-3 text-[15px] leading-relaxed text-slate-600">
                                                {feature.description}
                                            </p>
                                        </div>

                                        <div className="mt-7 flex flex-wrap gap-2 border-t border-slate-100 pt-5">
                                            {feature.specs.map((spec) => (
                                                <span
                                                    key={spec}
                                                    className="rounded-md border border-slate-200 bg-slate-50 px-2.5 py-1 font-mono text-xs text-slate-600"
                                                >
                                                    {spec}
                                                </span>
                                            ))}
                                        </div>
                                    </article>
                                );
                            })}
                        </div>
                    </div>
                </section>

                {/* Interactive Solutions / Use-Cases Section (AnyDesk-style use-case switcher) */}
                <section id="solutions" className="border-y border-slate-200 bg-[#f4f7fb] py-20 lg:py-28">
                    <div className="mx-auto max-w-7xl px-6 lg:px-8">
                        <div className="flex flex-col justify-between gap-6 lg:flex-row lg:items-end">
                            <div className="max-w-xl">
                                <p className="font-mono text-xs font-semibold tracking-[0.14em] text-[#2563eb] uppercase">
                                    SOLUTIONS FOR EVERY WORKFLOW
                                </p>
                                <h2 className="font-display mt-3 text-3xl font-extrabold tracking-tight text-[#0b1120] sm:text-4xl">
                                    One desktop client. Every remote scenario.
                                </h2>
                            </div>

                            <div className="inline-flex rounded-xl border border-slate-200 bg-white p-1.5 shadow-sm" role="tablist">
                                {Object.entries(SOLUTIONS).map(([key, item]) => (
                                    <button
                                        key={key}
                                        type="button"
                                        role="tab"
                                        aria-selected={activeSolution === key}
                                        onClick={() => setActiveSolution(key)}
                                        className={`rounded-lg px-4 py-2 text-sm font-semibold transition ${
                                            activeSolution === key
                                                ? 'bg-[#2563eb] text-white shadow-sm'
                                                : 'text-slate-600 hover:text-[#0b1120]'
                                        }`}
                                    >
                                        {item.label}
                                    </button>
                                ))}
                            </div>
                        </div>

                        <div className="mt-10 grid items-center gap-8 rounded-2xl border border-slate-200 bg-white p-8 shadow-sm lg:grid-cols-[1.2fr_0.9fr] lg:p-12">
                            <div>
                                <span className="font-mono text-xs font-semibold tracking-[0.12em] text-[#2563eb]">
                                    {solution.eyebrow}
                                </span>
                                <h3 className="font-display mt-3 text-2xl font-bold tracking-tight text-[#0b1120] sm:text-3xl">
                                    {solution.title}
                                </h3>
                                <p className="mt-4 text-[15px] leading-relaxed text-slate-600">{solution.description}</p>

                                <ul className="mt-6 space-y-3">
                                    {solution.bullets.map((bullet) => (
                                        <li key={bullet} className="flex items-start gap-3 text-sm text-slate-700">
                                            <span className="mt-0.5 inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-blue-50 text-[#2563eb]">
                                                <Check className="h-3.5 w-3.5" />
                                            </span>
                                            <span>{bullet}</span>
                                        </li>
                                    ))}
                                </ul>
                            </div>

                            {/* Sleek Device Card Preview */}
                            <div className="rounded-2xl border border-slate-800 bg-[#080d18] p-6 text-white shadow-xl">
                                <div className="flex items-center justify-between border-b border-white/10 pb-4">
                                    <span className="inline-flex items-center gap-2 font-mono text-xs text-blue-400">
                                        <Monitor className="h-4 w-4" />
                                        {solution.preview.mode}
                                    </span>
                                    <span className="inline-flex items-center gap-1.5 font-mono text-xs text-emerald-400">
                                        <span className="cd-pulse h-2 w-2 rounded-full bg-emerald-400" />
                                        Online
                                    </span>
                                </div>

                                <div className="mt-6">
                                    <div className="text-xs font-medium tracking-wider text-slate-400 uppercase">
                                        Target Computer
                                    </div>
                                    <div className="font-display mt-1 text-xl font-bold">{solution.preview.device}</div>
                                    <div className="mt-4 rounded-xl border border-white/10 bg-white/5 px-4 py-3 font-mono text-2xl font-semibold tracking-[0.14em] text-white">
                                        {solution.preview.id}
                                    </div>
                                </div>

                                <div className="mt-6 flex flex-wrap gap-2">
                                    {solution.preview.perms.map((perm) => (
                                        <span
                                            key={perm}
                                            className="inline-flex items-center gap-1.5 rounded-md border border-blue-500/30 bg-blue-500/15 px-2.5 py-1 font-mono text-xs text-blue-200"
                                        >
                                            <Check className="h-3 w-3 text-blue-400" />
                                            {perm}
                                        </span>
                                    ))}
                                </div>
                            </div>
                        </div>
                    </div>
                </section>

                {/* High-Contrast Dark Security Band (AnyDesk-style Security Showcase) */}
                <section id="security" className="bg-tech-grid-dark relative bg-[#080d18] py-20 text-white lg:py-28">
                    <div className="mx-auto grid max-w-7xl items-center gap-12 px-6 lg:grid-cols-2 lg:px-8">
                        <div>
                            <p className="font-mono text-xs font-semibold tracking-[0.14em] text-blue-400 uppercase">
                                ZERO-KNOWLEDGE SECURITY
                            </p>
                            <h2 className="font-display mt-3 text-3xl font-extrabold tracking-tight sm:text-4xl">
                                End-to-end encrypted. Your server never sees a single pixel.
                            </h2>
                            <p className="mt-4 text-base leading-relaxed text-slate-300">
                                ChuweyDesk is designed so the signaling server only coordinates the handshake. Video,
                                input, and unattended access credentials are verified directly between your machines.
                            </p>

                            <div className="mt-8 space-y-5">
                                <div className="flex gap-4">
                                    <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg border border-blue-500/30 bg-blue-500/15 text-blue-400">
                                        <Lock className="h-5 w-5" />
                                    </div>
                                    <div>
                                        <h3 className="font-semibold text-white">DTLS-SRTP Encrypted Media &amp; Input</h3>
                                        <p className="mt-1 text-sm text-slate-400">
                                            All H.264 video frames and remote mouse/keyboard events travel encrypted over WebRTC.
                                        </p>
                                    </div>
                                </div>
                                <div className="flex gap-4">
                                    <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg border border-emerald-500/30 bg-emerald-500/15 text-emerald-400">
                                        <KeyRound className="h-5 w-5" />
                                    </div>
                                    <div>
                                        <h3 className="font-semibold text-white">DTLS-Fingerprint-Bound Unattended Auth</h3>
                                        <p className="mt-1 text-sm text-slate-400">
                                            Argon2id verifiers stay in Windows Credential Manager. Challenge-response proofs bind to
                                            both peers’ DTLS fingerprints to stop relay MitM attacks.
                                        </p>
                                    </div>
                                </div>
                                <div className="flex gap-4">
                                    <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg border border-amber-500/30 bg-amber-500/15 text-amber-400">
                                        <ShieldCheck className="h-5 w-5" />
                                    </div>
                                    <div>
                                        <h3 className="font-semibold text-white">Minisign-Verified Updates</h3>
                                        <p className="mt-1 text-sm text-slate-400">
                                            The desktop updater verifies cryptographic signatures against the public key compiled into
                                            the binary before installing any release.
                                        </p>
                                    </div>
                                </div>
                            </div>
                        </div>

                        {/* Cryptographic Wire Diagram */}
                        <div className="rounded-2xl border border-white/10 bg-[#0d1424] p-7 font-mono text-xs shadow-2xl">
                            <div className="mb-5 flex items-center justify-between text-slate-400">
                                <span>CRYPTOGRAPHIC SESSION FLOW</span>
                                <span className="rounded bg-emerald-500/15 px-2 py-0.5 text-emerald-400">E2EE ACTIVE</span>
                            </div>

                            <div className="space-y-3">
                                <div className="flex items-center justify-between rounded-xl border border-white/10 bg-[#131d33] p-4">
                                    <span className="flex items-center gap-2.5 text-sm font-semibold text-white">
                                        <Laptop className="h-4 w-4 text-blue-400" />
                                        VIEWER PC
                                    </span>
                                    <span className="text-emerald-400">DTLS Fingerprint A</span>
                                </div>

                                <div className="flex items-center gap-3 pl-5 text-blue-300">
                                    <div className="h-7 w-0.5 bg-gradient-to-b from-blue-500 to-blue-300" />
                                    <span>WSS Signaling ({serverHost}) · SDP + ICE</span>
                                </div>

                                <div className="flex items-center justify-between rounded-xl border border-dashed border-white/20 bg-white/[0.03] p-4 text-slate-300">
                                    <span className="flex items-center gap-2.5">
                                        <Server className="h-4 w-4 text-amber-400" />
                                        SIGNALING / COTURN RELAY
                                    </span>
                                    <span className="text-slate-400">0 pixels · 0 passwords</span>
                                </div>

                                <div className="flex items-center gap-3 pl-5 text-emerald-300">
                                    <div className="h-7 w-0.5 bg-gradient-to-b from-blue-400 to-emerald-400" />
                                    <span>HMAC-SHA256(nonce ‖ fp_A ‖ fp_B) over DataChannel</span>
                                </div>

                                <div className="flex items-center justify-between rounded-xl border border-white/10 bg-[#131d33] p-4">
                                    <span className="flex items-center gap-2.5 text-sm font-semibold text-white">
                                        <Monitor className="h-4 w-4 text-emerald-400" />
                                        HOST PC
                                    </span>
                                    <span className="text-blue-400">DTLS Fingerprint B · Tray</span>
                                </div>
                            </div>
                        </div>
                    </div>
                </section>

                {/* Self-Hosted Deployment Section (AnyDesk Cloud vs On-Premises style) */}
                <section id="self-hosted" className="py-20 lg:py-28">
                    <div className="mx-auto max-w-7xl px-6 lg:px-8">
                        <div className="mx-auto max-w-2xl text-center">
                            <p className="font-mono text-xs font-semibold tracking-[0.14em] text-[#2563eb] uppercase">
                                ON-PREMISES BY DEFAULT
                            </p>
                            <h2 className="font-display mt-3 text-3xl font-extrabold tracking-tight text-[#0b1120] sm:text-4xl">
                                Your server. Your domain. Zero lock-in.
                            </h2>
                            <p className="mt-4 text-base text-slate-600">
                                Deploy the entire backend stack on any Ubuntu VPS in minutes with Docker Compose.
                            </p>
                        </div>

                        <div className="mt-14 grid gap-6 md:grid-cols-3">
                            <div className="rounded-2xl border border-slate-200 bg-white p-7">
                                <span className="font-mono text-xs font-semibold text-[#2563eb]">STEP 01</span>
                                <h3 className="font-display mt-3 text-xl font-bold">Install on Windows</h3>
                                <p className="mt-2.5 text-sm leading-relaxed text-slate-600">
                                    Run the signed 4.3 MB NSIS installer on both Windows PCs. Each machine gets a persistent
                                    9-digit ID automatically.
                                </p>
                            </div>
                            <div className="rounded-2xl border border-slate-200 bg-white p-7">
                                <span className="font-mono text-xs font-semibold text-[#2563eb]">STEP 02</span>
                                <h3 className="font-display mt-3 text-xl font-bold">Connect by 9-Digit ID</h3>
                                <p className="mt-2.5 text-sm leading-relaxed text-slate-600">
                                    Enter the remote computer’s ID to send an attended request or authenticate immediately
                                    with your unattended access password.
                                </p>
                            </div>
                            <div className="rounded-2xl border border-slate-200 bg-white p-7">
                                <span className="font-mono text-xs font-semibold text-[#2563eb]">STEP 03</span>
                                <h3 className="font-display mt-3 text-xl font-bold">Control Across Networks</h3>
                                <p className="mt-2.5 text-sm leading-relaxed text-slate-600">
                                    Stream hardware-encoded H.264 direct P2P or through your Ubuntu coturn relay with live
                                    FPS, bitrate, and RTT telemetry.
                                </p>
                            </div>
                        </div>
                    </div>
                </section>

                {/* Full-Width Brand Download Banner (AnyDesk signature high-impact CTA band) */}
                <section id="download" className="px-6 pb-20 lg:px-8 lg:pb-24">
                    <div
                        className="mx-auto max-w-7xl overflow-hidden rounded-3xl px-8 py-14 text-white shadow-[0_28px_70px_-24px_rgba(37,99,235,0.55)] sm:px-14 lg:flex lg:items-center lg:justify-between lg:py-16"
                        style={{
                            background: 'linear-gradient(135deg, #1d4ed8 0%, #2563eb 52%, #0f172a 100%)',
                        }}
                    >
                        <div className="max-w-2xl">
                            <p className="font-mono text-xs font-semibold tracking-[0.14em] text-blue-200 uppercase">
                                READY TO CONNECT
                            </p>
                            <h2 className="font-display mt-3 text-3xl font-extrabold tracking-tight sm:text-4xl">
                                Start your first remote session on {serverHost}.
                            </h2>
                            <p className="mt-3 text-base text-blue-100">
                                {release
                                    ? `Latest signed Windows release: v${release.version} (${release.file}).`
                                    : 'Pre-configured for Windows 10 & 11 (x64) with system tray unattended access and signed auto-updates.'}
                            </p>
                        </div>

                        <div className="mt-8 flex shrink-0 flex-wrap gap-3 lg:mt-0">
                            {release ? (
                                <a
                                    href={release.download_url}
                                    download={release.file}
                                    className="inline-flex items-center gap-2.5 rounded-xl bg-white px-7 py-4 text-base font-bold text-[#1d4ed8] shadow-lg transition hover:-translate-y-0.5 hover:bg-blue-50"
                                >
                                    <Download className="h-5 w-5" />
                                    Download v{release.version} ({sizeLabel})
                                </a>
                            ) : (
                                <a
                                    href="/up"
                                    target="_blank"
                                    rel="noopener noreferrer"
                                    className="inline-flex items-center gap-2.5 rounded-xl bg-white px-7 py-4 text-base font-bold text-[#1d4ed8] shadow-lg transition hover:-translate-y-0.5 hover:bg-blue-50"
                                >
                                    <Server className="h-5 w-5" />
                                    Server Health (/up)
                                </a>
                            )}
                        </div>
                    </div>
                </section>
            </main>

            {/* Footer */}
            <footer className="border-t border-slate-200 bg-[#f8fafc] py-12">
                <div className="mx-auto flex max-w-7xl flex-col items-center justify-between gap-4 px-6 sm:flex-row lg:px-8">
                    <div className="inline-flex items-center gap-2.5">
                        <BrandMark className="h-6 w-6" />
                        <span className="font-display text-base font-extrabold text-[#0b1120]">{appName}</span>
                    </div>
                    <div className="font-mono text-xs text-slate-500">
                        {serverHost} · WebRTC H.264 · Self-Hosted Remote Desktop
                    </div>
                </div>
            </footer>
        </div>
    );
}
