<?php

namespace App\Enums;

/**
 * How a session gets approved.
 */
enum AccessMode: string
{
    /** A person at the target computer accepts or declines the request. */
    case Attended = 'attended';
    /**
     * The target computer accepts on its own, then admits the viewer only after it proves
     * knowledge of the unattended access password set on that computer.
     */
    case Unattended = 'unattended';
}
