package com.markchess.bot;

/** The Rust engine. Not thread-safe: call from one thread only. */
final class Engine {
    static { System.loadLibrary("engine"); }
    static native int search(byte[] fens, double ms);
    static native void clear();
    static native int info(int i);

    static String uci(int m) {
        return sq(m & 63) + sq(m >> 6 & 63) + new String[]{"", "n", "b", "r", "q"}[m >> 12];
    }
    private static String sq(int n) { return "" + "abcdefgh".charAt(n % 8) + (1 + (n >> 3)); }
}
