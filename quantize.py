# python3 tools/quantize.py k128.bin  -> net.bin (the net that search.rs includes)
import sys, numpy as np
H = 128
w = np.fromfile(sys.argv[1], '<f4')
ft = w[:3840 * H].reshape(5, 768 * H)          # 4 king zones + a shared set, folded into the zones
ft = np.round((ft[:4] + ft[4]) * 255).ravel()
bias = np.round(w[3840 * H:3841 * H] * 255)
out = np.round(w[3841 * H:] * 64)
assert abs(ft).max() < 1000 and abs(out).max() < 32767
np.concatenate([ft, bias, out]).astype('<i2').tofile('net.bin')
