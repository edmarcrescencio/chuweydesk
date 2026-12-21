<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Services\ReleaseRepository;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Response;
use Symfony\Component\HttpFoundation\BinaryFileResponse;

/**
 * Tauri updater endpoint (dynamic server format). Public: the response is only a
 * pointer to a signed artifact, and the client verifies the signature itself.
 */
class UpdateController extends Controller
{
    public function __construct(private ReleaseRepository $releases) {}

    /**
     * GET /api/v1/updates/{target}/{arch}/{currentVersion} — 200 with the update, or 204.
     */
    public function check(string $target, string $arch, string $currentVersion): JsonResponse|Response
    {
        $update = $this->releases->updateFor("{$target}-{$arch}", $currentVersion);
        if ($update === null) {
            return response()->noContent();
        }

        return response()->json([
            'version' => $update['version'],
            'notes' => $update['notes'],
            'pub_date' => $update['pub_date'],
            'url' => route('api.v1.updates.download', ['file' => $update['file']]),
            'signature' => $update['signature'],
        ]);
    }

    /**
     * GET /api/v1/updates/download/{file} — only files listed in the manifest.
     */
    public function download(string $file): BinaryFileResponse
    {
        $path = $this->releases->pathFor($file);
        abort_if($path === null, 404);

        return response()->download($path, $file, ['Content-Type' => 'application/octet-stream']);
    }
}
