package com.markchess.bot;

public class EngineTest {
    public static void main(String[] args) throws Exception {
        Throwable[] failed = {null};
        Thread t = new Thread(null, () -> {
            // white mates in one: a1a8
            String m = Engine.uci(Engine.search("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1".getBytes(), 200));
            if (!m.equals("a1a8")) throw new AssertionError("expected a1a8, got " + m);
            Engine.clear();
            long start = System.nanoTime();
            Engine.search("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".getBytes(), 1000);
            System.out.println("OK: depth " + Engine.info(0) + ", " + Engine.info(2) + " nodes, "
                    + (System.nanoTime() - start) / 1_000_000 + " ms");
        }, "engine", 8 << 20);
        t.setUncaughtExceptionHandler((x, e) -> failed[0] = e);
        t.start();
        t.join();
        if (failed[0] != null) throw new AssertionError(failed[0]);
    }
}
