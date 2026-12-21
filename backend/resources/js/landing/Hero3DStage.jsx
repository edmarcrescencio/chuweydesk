import React, { useEffect, useRef, useState } from 'react';
import * as THREE from 'three';

function createScreenTexture(label, accentHex, idText) {
    const c = document.createElement('canvas');
    c.width = 512;
    c.height = 320;
    const ctx = c.getContext('2d');

    const grad = ctx.createLinearGradient(0, 0, 512, 320);
    grad.addColorStop(0, '#0f172a');
    grad.addColorStop(1, '#070b14');
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, 512, 320);

    // Top window bar
    ctx.fillStyle = 'rgba(255,255,255,0.06)';
    ctx.fillRect(0, 0, 512, 38);
    ctx.fillStyle = accentHex;
    ctx.beginPath();
    ctx.arc(22, 19, 5, 0, Math.PI * 2);
    ctx.fill();

    ctx.fillStyle = '#f1f5f9';
    ctx.font = '600 14px monospace';
    ctx.fillText(label, 38, 24);
    ctx.fillStyle = '#94a3b8';
    ctx.fillText(idText, 382, 24);

    // UI Cards inside screen
    ctx.strokeStyle = 'rgba(255,255,255,0.12)';
    ctx.lineWidth = 1.5;

    ctx.fillStyle = 'rgba(37, 99, 235, 0.18)';
    ctx.fillRect(24, 58, 202, 128);
    ctx.strokeRect(24, 58, 202, 128);

    ctx.fillStyle = 'rgba(255,255,255,0.05)';
    ctx.fillRect(244, 58, 244, 226);
    ctx.strokeRect(244, 58, 244, 226);

    ctx.fillStyle = 'rgba(16, 185, 129, 0.16)';
    ctx.fillRect(24, 204, 202, 80);
    ctx.strokeRect(24, 204, 202, 80);

    // Telemetry lines
    for (let i = 0; i < 6; i++) {
        ctx.fillStyle = i === 0 ? accentHex : 'rgba(226,232,240,0.22)';
        ctx.fillRect(262, 82 + i * 28, 122 + ((i * 47) % 88), 8);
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
        color: 0x162033,
        metalness: 0.72,
        roughness: 0.25,
    });

    const body = new THREE.Mesh(new THREE.BoxGeometry(2.75, 1.78, 0.14), chassisMat);
    g.add(body);

    const trim = new THREE.LineSegments(
        new THREE.EdgesGeometry(new THREE.BoxGeometry(2.77, 1.8, 0.15)),
        new THREE.LineBasicMaterial({ color: accentHex, transparent: true, opacity: 0.65 }),
    );
    g.add(trim);

    const screenMat = new THREE.MeshStandardMaterial({
        map: createScreenTexture(label, accentHex, idText),
        emissive: new THREE.Color(accentHex),
        emissiveIntensity: 0.16,
        roughness: 0.2,
        metalness: 0.1,
    });
    const screen = new THREE.Mesh(new THREE.PlaneGeometry(2.55, 1.58), screenMat);
    screen.position.z = 0.075;
    g.add(screen);

    const neck = new THREE.Mesh(new THREE.BoxGeometry(0.28, 0.75, 0.1), chassisMat);
    neck.position.set(0, -1.2, -0.05);
    g.add(neck);

    const base = new THREE.Mesh(new THREE.BoxGeometry(1.15, 0.07, 0.68), chassisMat);
    base.position.set(0, -1.56, 0.06);
    g.add(base);

    return g;
}

export default function Hero3DStage() {
    const shellRef = useRef(null);
    const canvasRef = useRef(null);
    const modeRef = useRef('p2p');
    const [mode, setMode] = useState('p2p');

    useEffect(() => {
        modeRef.current = mode;
    }, [mode]);

    useEffect(() => {
        const shell = shellRef.current;
        const canvas = canvasRef.current;
        if (!shell || !canvas) return;

        let renderer;
        try {
            renderer = new THREE.WebGLRenderer({
                canvas,
                antialias: true,
                alpha: true,
                powerPreference: 'high-performance',
            });
        } catch {
            return;
        }

        renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
        renderer.toneMapping = THREE.ACESFilmicToneMapping;
        renderer.toneMappingExposure = 1.18;

        const scene = new THREE.Scene();
        const camera = new THREE.PerspectiveCamera(38, 1, 0.1, 100);
        camera.position.set(0, 2.3, 8.0);
        camera.lookAt(0, 0.22, 0);

        scene.add(new THREE.AmbientLight(0x94b4e8, 0.65));
        const keyLight = new THREE.DirectionalLight(0xffffff, 1.6);
        keyLight.position.set(5, 8, 6);
        scene.add(keyLight);

        const blueRim = new THREE.PointLight(0x2563eb, 9, 18);
        blueRim.position.set(-4.5, 2.5, 2.5);
        scene.add(blueRim);

        const emeraldFill = new THREE.PointLight(0x10b981, 5, 16);
        emeraldFill.position.set(4.5, 1.5, 3);
        scene.add(emeraldFill);

        const rig = new THREE.Group();
        scene.add(rig);

        const grid = new THREE.GridHelper(18, 26, 0x3b82f6, 0x1e293b);
        grid.position.y = -1.55;
        grid.material.opacity = 0.36;
        grid.material.transparent = true;
        rig.add(grid);

        const viewerPC = createMonitor(-2.25, 0.34, 'VIEWER · PC1', '#4f86ff', '482 913 075');
        const hostPC = createMonitor(2.25, -0.34, 'HOST · PC2', '#10b981', '733 308 937');
        rig.add(viewerPC, hostPC);

        const relayGroup = new THREE.Group();
        relayGroup.position.set(0, 1.45, -1.2);
        const relayCore = new THREE.Mesh(
            new THREE.OctahedronGeometry(0.42, 0),
            new THREE.MeshStandardMaterial({
                color: 0x2563eb,
                emissive: 0x2563eb,
                emissiveIntensity: 0.8,
                metalness: 0.5,
                roughness: 0.2,
                wireframe: true,
                transparent: true,
                opacity: 0.4,
            }),
        );
        const relayHalo = new THREE.Mesh(
            new THREE.TorusGeometry(0.68, 0.015, 12, 48),
            new THREE.MeshBasicMaterial({ color: 0x4f86ff, transparent: true, opacity: 0.38 }),
        );
        relayHalo.rotation.x = Math.PI * 0.45;
        relayGroup.add(relayCore, relayHalo);
        rig.add(relayGroup);

        const p2pCurve = new THREE.QuadraticBezierCurve3(
            new THREE.Vector3(-1.35, 0.15, 0.35),
            new THREE.Vector3(0, 0.85, 1.25),
            new THREE.Vector3(1.35, 0.15, 0.35),
        );
        const relayCurveA = new THREE.QuadraticBezierCurve3(
            new THREE.Vector3(-1.35, 0.25, 0.2),
            new THREE.Vector3(-0.9, 1.35, -0.45),
            new THREE.Vector3(0, 1.45, -1.2),
        );
        const relayCurveB = new THREE.QuadraticBezierCurve3(
            new THREE.Vector3(0, 1.45, -1.2),
            new THREE.Vector3(0.9, 1.35, -0.45),
            new THREE.Vector3(1.35, 0.25, 0.2),
        );

        const buildTube = (curve, color, opacity) =>
            new THREE.Mesh(
                new THREE.TubeGeometry(curve, 48, 0.024, 8, false),
                new THREE.MeshBasicMaterial({ color, transparent: true, opacity }),
            );

        const p2pTube = buildTube(p2pCurve, 0x4f86ff, 0.9);
        const relayTubeA = buildTube(relayCurveA, 0xf59e0b, 0.8);
        const relayTubeB = buildTube(relayCurveB, 0xf59e0b, 0.8);
        rig.add(p2pTube, relayTubeA, relayTubeB);

        const packets = [];
        const packetGeo = new THREE.SphereGeometry(0.07, 14, 14);
        for (let i = 0; i < 8; i++) {
            const mat = new THREE.MeshBasicMaterial({ color: i % 2 === 0 ? 0x93c5fd : 0x34d399 });
            const mesh = new THREE.Mesh(packetGeo, mat);
            rig.add(mesh);
            packets.push({ mesh, offset: i / 8, dir: i % 2 === 0 ? 1 : -1 });
        }

        let targetRotY = 0;
        let targetRotX = 0.04;
        let dragging = false;
        let lastX = 0;
        let lastY = 0;

        const onPointerDown = (e) => {
            dragging = true;
            lastX = e.clientX;
            lastY = e.clientY;
            canvas.setPointerCapture(e.pointerId);
        };
        const onPointerUp = () => {
            dragging = false;
        };
        const onPointerMove = (e) => {
            if (!dragging) return;
            targetRotY += (e.clientX - lastX) * 0.0065;
            targetRotX = Math.max(-0.35, Math.min(0.45, targetRotX + (e.clientY - lastY) * 0.005));
            lastX = e.clientX;
            lastY = e.clientY;
        };

        canvas.addEventListener('pointerdown', onPointerDown);
        canvas.addEventListener('pointerup', onPointerUp);
        canvas.addEventListener('pointercancel', onPointerUp);
        canvas.addEventListener('pointermove', onPointerMove);

        const resize = () => {
            const rect = shell.getBoundingClientRect();
            const w = Math.max(1, Math.floor(rect.width));
            const h = Math.max(1, Math.floor(rect.height));
            renderer.setSize(w, h, false);
            camera.aspect = w / h;
            camera.updateProjectionMatrix();
        };
        resize();
        const ro = new ResizeObserver(resize);
        ro.observe(shell);

        const clock = new THREE.Clock();
        const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        let rafId = 0;

        const animate = () => {
            rafId = requestAnimationFrame(animate);
            const t = clock.getElapsedTime();
            const isP2P = modeRef.current === 'p2p';

            p2pTube.visible = isP2P;
            relayTubeA.visible = !isP2P;
            relayTubeB.visible = !isP2P;
            relayCore.material.color.setHex(isP2P ? 0x2563eb : 0xf59e0b);
            relayCore.material.emissive.setHex(isP2P ? 0x2563eb : 0xf59e0b);
            relayCore.material.opacity = isP2P ? 0.35 : 1;
            relayHalo.material.color.setHex(isP2P ? 0x4f86ff : 0xf59e0b);

            if (!reducedMotion) {
                rig.rotation.y += (targetRotY + Math.sin(t * 0.35) * 0.08 - rig.rotation.y) * 0.06;
                rig.rotation.x += (targetRotX - rig.rotation.x) * 0.06;
                viewerPC.position.y = 0.05 + Math.sin(t * 1.1) * 0.05;
                hostPC.position.y = 0.05 + Math.sin(t * 1.1 + 1.4) * 0.05;
                relayCore.rotation.y = t * 0.9;
                relayCore.rotation.x = t * 0.45;
                relayHalo.rotation.z = -t * 0.5;
            }

            const speed = isP2P ? 0.36 : 0.28;
            for (const p of packets) {
                let u = (p.offset + t * speed * p.dir) % 1;
                if (u < 0) u += 1;
                if (isP2P) {
                    p.mesh.position.copy(p2pCurve.getPoint(u));
                } else if (u < 0.5) {
                    p.mesh.position.copy(relayCurveA.getPoint(u * 2));
                } else {
                    p.mesh.position.copy(relayCurveB.getPoint((u - 0.5) * 2));
                }
            }

            renderer.render(scene, camera);
        };
        animate();

        return () => {
            cancelAnimationFrame(rafId);
            ro.disconnect();
            canvas.removeEventListener('pointerdown', onPointerDown);
            canvas.removeEventListener('pointerup', onPointerUp);
            canvas.removeEventListener('pointercancel', onPointerUp);
            canvas.removeEventListener('pointermove', onPointerMove);
            renderer.dispose();
        };
    }, []);

    return (
        <div
            ref={shellRef}
            className="relative aspect-[4/3.35] min-h-[380px] w-full overflow-hidden rounded-2xl border border-slate-800 bg-[#080d18] shadow-[0_32px_80px_-24px_rgba(11,17,32,0.45)]"
            aria-label="Interactive 3D remote desktop connection visualization"
        >
            <div
                className="pointer-events-none absolute inset-0"
                style={{
                    background:
                        'radial-gradient(circle at 50% 42%, rgba(37, 99, 235, 0.2), transparent 65%)',
                }}
            />
            <canvas ref={canvasRef} className="absolute inset-0 h-full w-full cursor-grab active:cursor-grabbing" />

            {/* Top HUD */}
            <div className="pointer-events-none absolute top-4 right-4 left-4 z-10 flex items-center justify-between gap-2">
                <div className="inline-flex items-center gap-2 rounded-lg border border-white/10 bg-[#070b14]/80 px-3 py-1.5 font-mono text-xs text-slate-300 backdrop-blur-md">
                    <span className="cd-pulse h-2 w-2 rounded-full bg-emerald-400 shadow-[0_0_8px_#10b981]" />
                    <strong className="text-white">{mode === 'p2p' ? 'DIRECT P2P' : 'TURN RELAY'}</strong>
                    <span className="text-slate-400">{mode === 'p2p' ? '14 ms' : '38 ms'}</span>
                </div>
                <div className="inline-flex items-center gap-2 rounded-lg border border-white/10 bg-[#070b14]/80 px-3 py-1.5 font-mono text-xs text-slate-300 backdrop-blur-md">
                    <span>DTLS-SRTP</span>
                    <strong className="text-blue-400">E2EE</strong>
                </div>
            </div>

            {/* Bottom Controls */}
            <div className="absolute right-4 bottom-4 left-4 z-10 flex flex-wrap items-center justify-between gap-2">
                <div
                    className="inline-flex rounded-lg border border-white/15 bg-[#070b14]/85 p-1 backdrop-blur-md"
                    role="group"
                    aria-label="Simulate connection path"
                >
                    <button
                        type="button"
                        onClick={() => setMode('p2p')}
                        className={`rounded-md px-3 py-1.5 font-mono text-xs font-medium transition ${
                            mode === 'p2p'
                                ? 'bg-[#2563eb] text-white shadow-sm'
                                : 'text-slate-400 hover:text-white'
                        }`}
                    >
                        Direct P2P
                    </button>
                    <button
                        type="button"
                        onClick={() => setMode('relay')}
                        className={`rounded-md px-3 py-1.5 font-mono text-xs font-medium transition ${
                            mode === 'relay'
                                ? 'bg-amber-500 text-slate-950 shadow-sm'
                                : 'text-slate-400 hover:text-white'
                        }`}
                    >
                        TURN Relay
                    </button>
                </div>
                <span className="rounded-lg border border-white/10 bg-[#070b14]/75 px-2.5 py-1.5 font-mono text-[11px] text-slate-400 backdrop-blur-md">
                    Drag to orbit 3D
                </span>
            </div>
        </div>
    );
}
