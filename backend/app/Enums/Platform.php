<?php

namespace App\Enums;

enum Platform: string
{
    case Windows = 'windows';
    case Macos = 'macos';
    case Linux = 'linux';
    case Android = 'android';
}
