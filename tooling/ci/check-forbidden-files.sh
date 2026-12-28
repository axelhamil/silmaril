#!/usr/bin/env bash
# Fails when an NVIDIA library, a Windows binary or neural weights are anywhere in the history of HEAD: a file added
# then deleted is still published. Works on Git objects, so it needs a full clone.
set -euo pipefail

max_bytes=$((2 * 1024 * 1024))
extensions='dll|exe|sys|lib|bin|safetensors|onnx|pt|pth|ckpt|gguf|ggml|npy|npz|tflite|weights'

if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
  echo "the clone is shallow, the history cannot be checked" >&2
  exit 1
fi

found=0
report() {
  echo "forbidden: $1 ($2)" >&2
  found=1
}

shopt -s nocasematch
while read -r kind object size path; do
  [ "$kind" = blob ] || continue

  if [[ $path =~ \.($extensions)$ || $path =~ nvngx[^/]*\.so ]]; then
    report "$path" "file type"
  elif [ "$size" -gt "$max_bytes" ]; then
    report "$path" "$size bytes, more than $max_bytes"
  elif [ "$size" -gt 1024 ] && [ "$(git cat-file blob "$object" 2>/dev/null | head -c 2 | tr -d '\0')" = MZ ]; then
    report "$path" "Windows binary"
  fi
done < <(git rev-list --objects HEAD | git cat-file --batch-check='%(objecttype) %(objectname) %(objectsize) %(rest)')

exit "$found"
