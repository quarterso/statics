"""An independent look at a hose with an end that moves, for tests/rows_desk.rs: python3 -I hose.py

The shape of least bending of an even strip of length 1 obeys theta'' = p sin(theta) - q cos(theta), with p and q the force at its end
(Euler's elastica). The program solves it in small steps all at once. This script shoots instead: it walks along the hose with
Runge-Kutta from a guess of the first bend and of the force, and corrects the three until the end arrives where it should.
The length needed is by hand: two arcs to the same side and the straight line between the centers of the arcs.
Only the standard library.
"""
import math


def walk(k0, p, q, steps=4000):
    def slope(s):
        return (s[1], p * math.sin(s[0]) - q * math.cos(s[0]), math.cos(s[0]), math.sin(s[0]))

    s, h, most = [0.0, k0, 0.0, 0.0], 1 / steps, abs(k0)
    for _ in range(steps):
        a = slope(s)
        b = slope([u + h / 2 * v for u, v in zip(s, a)])
        c = slope([u + h / 2 * v for u, v in zip(s, b)])
        d = slope([u + h * v for u, v in zip(s, c)])
        s = [u + h / 6 * (a[i] + 2 * b[i] + 2 * c[i] + d[i]) for i, u in enumerate(s)]
        most = max(most, abs(s[1]))
    return s, most


def tightest(length, x, y, heading, guess):
    want, v = (heading, x / length, y / length), list(guess)

    def miss(v):
        s = walk(*v)[0]
        return [s[0] - want[0], s[2] - want[1], s[3] - want[2]]

    for _ in range(20):
        f = miss(v)
        if max(map(abs, f)) < 1e-10:
            break
        cols = [[(b - a) / 1e-5 for a, b in zip(f, miss([v[j] + (1e-5 if j == i else 0) for j in range(3)]))] for i in range(3)]
        m = [[cols[c][r] for c in range(3)] + [-f[r]] for r in range(3)]
        for c in range(3):
            i = max(range(c, 3), key=lambda r: abs(m[r][c]))
            m[c], m[i] = m[i], m[c]
            for r in range(3):
                if r != c:
                    m[r] = [a - m[r][c] / m[c][c] * b for a, b in zip(m[r], m[c])]
        v = [v[i] + m[i][3] / m[i][i] for i in range(3)]
    assert max(map(abs, miss(v))) < 1e-10
    return length / walk(*v)[1]


if __name__ == "__main__":
    # Hoses of 1000 mm that leave the fixed end along x; the moving end is 300 mm below. Both fittings point along x.
    for x, guess in ((0, (2.2, 0.0, 22.4)), (40, (2.5, -0.7, 22.3)), (360, (2.8, 0.1, 15.5)), (400, (2.6, 1.6, 14.3))):
        need = math.hypot(x, 300 - 2 * 130) + math.pi * 130
        print(f"out by {x} mm: needed {need:.3f} mm, slack {1000 - need:.3f} mm, tightest radius {tightest(1000, x, -300, -math.pi, guess):.3f} mm")
    need = math.hypot(500 - 130, 300 - 130) + math.pi / 2 * 130
    print(f"turned by 90 deg at 500 mm: needed {need:.3f} mm, tightest radius {tightest(1000, 500, -300, -math.pi / 2, (5.4, -24.0, 17.3)):.3f} mm")
