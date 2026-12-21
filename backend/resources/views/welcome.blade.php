<!DOCTYPE html>
<html lang="{{ str_replace('_', '-', app()->getLocale()) }}">
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>ChuweyDesk — Fast, Secure Self-Hosted Remote Desktop for Windows</title>
    <meta name="description" content="Access any Windows PC across any network with hardware-encoded H.264 over WebRTC, granular per-session permissions, and zero-knowledge unattended access.">

    <link rel="preconnect" href="https://fonts.googleapis.com">
    <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
    <link href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500;600&family=Plus+Jakarta+Sans:wght@400;500;600;700;800&family=Syne:wght@600;700;800&display=swap" rel="stylesheet">

    @viteReactRefresh
    @vite(['resources/css/app.css', 'resources/js/landing.jsx'])
</head>
<body class="bg-white text-[#0b1120] antialiased selection:bg-[#2563eb] selection:text-white">
    <div id="landing-root"></div>

    <script>
        window.__CHUWEYDESK_LANDING__ = @json($landingProps);
    </script>
</body>
</html>
