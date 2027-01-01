from pathlib import Path

import cv2
import numpy as np


def classify(image: np.ndarray) -> dict:
    pixels = image.astype(float) / 255
    alpha = pixels[:, :, 3].flatten()
    rgb = pixels[:, :, :3].reshape(-1, 3)
    if not alpha.any():
        raise ValueError("invisible texture")
    bins, weights = np.unique((rgb * 15).astype(int), axis=0, return_inverse=True)
    dominant = bins[np.bincount(weights.flatten(), weights=alpha).argmax()]
    linear = np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)
    lms = np.cbrt(
        np.average(linear, axis=0, weights=alpha)
        @ np.array(
            [
                [0.412222, 0.536333, 0.051446],
                [0.211903, 0.6807, 0.107397],
                [0.088302, 0.281719, 0.629979],
            ]
        ).T
    )
    lab = (
        np.array(
            [
                [0.210454, 0.793618, -0.004072],
                [1.977998, -2.428592, 0.450594],
                [0.025904, 0.782772, -0.808676],
            ]
        )
        @ lms
    )
    return {
        "opacity": float(alpha.mean()),
        "dominant": (dominant * 17).tolist(),
        "variation": float(np.std(rgb[alpha > 0].mean(axis=1))),
        "oklab": lab.round(4).tolist(),
        "tone": "dark" if lab[0] < 0.5 else "light" if lab[0] > 0.72 else "mid",
        "neutral": bool(np.linalg.norm(lab[1:]) < 0.04),
    }


def decode_texture(data: bytes) -> np.ndarray:
    image = cv2.imdecode(np.frombuffer(data, np.uint8), cv2.IMREAD_UNCHANGED)
    if image is None:
        raise ValueError("Cannot decode block texture")
    if image.ndim == 2:
        return cv2.cvtColor(image, cv2.COLOR_GRAY2RGBA)
    if image.shape[2] == 3:
        return cv2.cvtColor(image, cv2.COLOR_BGR2RGBA)
    return cv2.cvtColor(image, cv2.COLOR_BGRA2RGBA)


def contact_sheet(
    samples: dict[str, np.ndarray], blocks: dict, destination: Path
) -> None:
    rows = (len(samples) + 3) // 4
    background = np.array([37, 41, 50], dtype=np.uint8)
    sheet = np.full((rows * 100, 1280, 3), background, dtype=np.uint8)
    ordered = sorted(samples.items(), key=lambda entry: blocks[entry[0]]["oklab"])

    for index, (name, image) in enumerate(ordered):
        left = index % 4 * 320
        top = index // 4 * 100
        tile = cv2.resize(image, (64, 64), interpolation=cv2.INTER_NEAREST)
        alpha = tile[:, :, 3:] / 255
        visible = tile[:, :, :3] * alpha + background * (1 - alpha)
        sheet[top : top + 64, left : left + 64] = visible
        cv2.putText(
            sheet,
            name,
            (left, top + 82),
            cv2.FONT_HERSHEY_SIMPLEX,
            0.38,
            (250, 250, 250),
            1,
            cv2.LINE_AA,
        )

    if not cv2.imwrite(str(destination), cv2.cvtColor(sheet, cv2.COLOR_RGB2BGR)):
        raise OSError(f"Could not write {destination}")
