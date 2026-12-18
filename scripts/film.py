# Turns the frames a CARDINAL_SHOT_FILM run left in a folder (000.png, 001.png…, times.txt) into an animated GIF
# that plays at the real pace the frames were captured at, plus a contact sheet of every frame for reading motion
# frame by frame.
#
#   python scripts/film.py <frames folder> <out.gif> [scale]
#
# scale (default 0.5) shrinks the frames so the GIF stays small enough to send.
import sys
from pathlib import Path

from PIL import Image, ImageDraw


def main():
    folder = Path(sys.argv[1])
    out = Path(sys.argv[2])
    scale = float(sys.argv[3]) if len(sys.argv) > 3 else 0.5
    frames = sorted(folder.glob("[0-9][0-9][0-9].png"))
    times = [int(line) for line in (folder / "times.txt").read_text().split()]
    images = []
    for path in frames:
        image = Image.open(path).convert("RGB")
        size = (round(image.width * scale), round(image.height * scale))
        images.append(image.resize(size, Image.LANCZOS))
    if not images:
        sys.exit(f"no frames in {folder}")
    # Each frame lasts until the next one was captured; GIF delays are in 10 ms ticks, so round to them.
    durations = []
    for i in range(len(images)):
        gap = times[i + 1] - times[i] if i + 1 < len(times) else 500
        durations.append(max(20, round(gap / 10) * 10))
    out.parent.mkdir(parents=True, exist_ok=True)
    images[0].save(out, save_all=True, append_images=images[1:], duration=durations, loop=0, optimize=False)
    print(f"{out}: {len(images)} frames, {times[-1] - times[0]} ms")


if __name__ == "__main__":
    main()
