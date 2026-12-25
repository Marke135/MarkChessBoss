#!/bin/sh
# NNUE training, run from the project folder: sh tools/train.sh
# 1) zcat nnue_data.txt.gz | /tmp/nn/train convert data.bin        (run inside /tmp/nn; 20M lines: ~20 s)
# 2) timeout 298 /tmp/nn/train 128 16 k128.bin 265                  (repeat until epoch 15; resumes from k128.bin.ck)
# 3) python3 tools/quantize.py /tmp/nn/k128.bin                     (writes net.bin), then tools/build.sh
set -e
mkdir -p /tmp/nn
sed 's|#\[no_mangle\]||; s|^//!|//|' engine_core.rs > /tmp/nn/engine_core.rs
sed 's|#\[no_mangle\]||' search.rs > /tmp/nn/search.rs
cp tables.rs net.bin /tmp/nn/
cp tools/train.rs /tmp/nn/train.rs
${RUSTC:-rustc-1.97} --edition 2021 -C opt-level=3 -C target-cpu=native /tmp/nn/train.rs -o /tmp/nn/train
