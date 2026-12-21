import React from 'react';
import { createRoot } from 'react-dom/client';
import LandingPage from './landing/LandingPage';

const rootEl = document.getElementById('landing-root');

if (rootEl) {
    const props = window.__CHUWEYDESK_LANDING__ ?? {
        appName: 'ChuweyDesk',
        serverHost: window.location.host,
        release: null,
    };

    createRoot(rootEl).render(
        <React.StrictMode>
            <LandingPage {...props} />
        </React.StrictMode>,
    );
}
