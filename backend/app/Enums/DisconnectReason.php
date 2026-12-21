<?php

namespace App\Enums;

enum DisconnectReason: string
{
    /** The person ended the session. */
    case UserEnded = 'user_ended';
    /** The connection was lost and could not be recovered. */
    case NetworkLost = 'network_lost';
    /** The application closed or failed. */
    case AppClosed = 'app_closed';
    case Error = 'error';
    /** The session reached the configured maximum length. */
    case TimeLimit = 'time_limit';
    /** Approved, but the media connection never came up. */
    case MediaTimeout = 'media_timeout';
    /**
     * Unattended session: the viewer failed the password check on the host. Only the host
     * of an unattended session may report it; it counts towards the lockout.
     */
    case AuthFailed = 'auth_failed';
}
