"""Interval coverage on an identical-arms run: split the deals into chunks,
bootstrap each chunk exactly as gm_lab does, and count how many 95% intervals
exclude zero (the true value, by symmetry)."""
import csv, random, statistics, sys

rows = list(csv.DictReader(open(sys.argv[1])))
means = [float(r["sum_a_minus_b"]) / int(r["decisions"]) for r in rows]
chunk = int(sys.argv[2])
rng = random.Random(0xB007)

def ci(xs, iters=4000):
    n = len(xs)
    boot = sorted(sum(rng.choices(xs, k=n)) / n for _ in range(iters))
    return boot[int(iters * 0.025)], boot[min(int(iters * 0.975), iters - 1)]

excluded = 0
chunks = [means[i:i + chunk] for i in range(0, len(means) - chunk + 1, chunk)]
for xs in chunks:
    lo, hi = ci(xs)
    m = statistics.fmean(xs)
    out = not (lo <= 0.0 <= hi)
    excluded += out
    print(f"  chunk mean {m:+.3f}  [{lo:+.3f}, {hi:+.3f}]  half-width {(hi - lo) / 2:.3f}{'   <-- excludes 0' if out else ''}")
lo, hi = ci(means)
print(f"deals={len(means)} chunks={len(chunks)} of {chunk}: {excluded} intervals exclude zero "
      f"(expected {0.05 * len(chunks):.1f});  all deals: mean {statistics.fmean(means):+.3f} [{lo:+.3f}, {hi:+.3f}]")
sd = statistics.stdev(means)
print(f"per-deal sd {sd:.3f}; normal-theory half-width at {chunk} deals {1.96 * sd / chunk ** 0.5:.3f}")
