#!/bin/bash
# Rebuild the fighters' game files from the Meshy outputs in art/rig/<name>/ (git-ignored).
#   art/rig/<name>/rigged.glb    Meshy rigging result (24-bone humanoid)
#   art/rig/<name>/clips-a.glb   animate task, actions 210,191,192,193,207,138,156,174,178,187
#   art/rig/<name>/clips-b.glb   animate task, actions 351,7,412,21,20,87
# Clips were bought on each fighter's own rig, so no retargeting is needed.
# Needs Pillow for the texture resize: PY=~/.local/arena-venv/bin/python3 (see README).
set -euo pipefail
PY=${PY:-$HOME/.local/arena-venv/bin/python3}
for name in lena infantry; do
  src=art/rig/$name
  "$PY" -I tools/glb_resize_textures.py $src/rigged.glb assets/characters/$name.glb --max 1024
  python3 -I tools/glb_strip_anims.py $src/clips-a.glb assets/animations/$name-a.glb
  python3 -I tools/glb_strip_anims.py $src/clips-b.glb assets/animations/$name-b.glb
  # A guard stance that loops: the bounce before the straight punch of action 210.
  python3 -I tools/glb_loop_clip.py $src/clips-a.glb assets/animations/$name-idle.glb --anim 0 --from 0.35 --to 1.45 --blend 0.3
done
ls -la assets/characters assets/animations
