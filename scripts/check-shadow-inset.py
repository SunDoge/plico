"""Reproduce the broad-shadow polynomial coefficients and bound sampled error."""

import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def inset(t):
    # Solve shadow_corner_curve(len, rho) == 1 in normalized coordinates.
    y = 1 - t * t
    low, high = 0., 1.
    for _ in range(52):
        x = (low + high) / 2
        r = min(x, y) / max(x, y)
        p = (((-0.926054 * r + 3.15601) * r - 3.64122) * r + 1.26803) * r + 0.268531
        length = math.hypot(x, y)
        if length > 1 / (1 - r * r * min(1, length) * p):
            high = x
        else:
            low = x
    return 1 - (low + high) / 2


def fit(start, end):
    # Project onto T0..T5 at Chebyshev nodes, then convert to Horner order.
    angles = [math.pi * (i + 0.5) / 512 for i in range(512)]
    values = [inset(start + (end - start) * (math.cos(a) + 1) / 2) for a in angles]
    previous = [0.] * 6
    current = [1.] + [0.] * 5
    result = previous.copy()
    for k in range(6):
        scale = 2 if k else 1
        weight = scale * sum(v * math.cos(k * a) for v, a in zip(values, angles)) / len(values)
        result = [c + weight * x for c, x in zip(result, current)]
        previous, current = current, [scale * x - y for x, y in zip([0.] + current, previous)]
    return [round(c, 8) for c in result]


def main():
    shader = (ROOT / 'crates/plico-wgpu/src/quad.wgsl').read_text()
    bounds = [0., 0.0625, 0.125, 0.44, 1.]
    for start, end in zip(bounds, bounds[1:]):
        coeffs = fit(start, end)
        for group in (coeffs[:4], coeffs[4:]):
            literal = ', '.join(f'{c:.8f}'.rstrip('0') for c in group)
            if literal not in shader:
                raise ValueError(f'expected coefficients {literal}')
        worst = 0.
        for i in range(4097):
            u = i / 2048 - 1
            t = start + (end - start) * (u + 1) / 2
            estimate = sum(c * u**k for k, c in enumerate(coeffs))
            worst = max(worst, abs(inset(t) - estimate))
        print(start, end, worst)
        if worst > 0.00022:
            raise ValueError('normalized corner error exceeds tolerance')


if __name__ == '__main__':
    main()
