from playwright.sync_api import sync_playwright
import pathlib
with sync_playwright() as p:
    b=p.chromium.launch();g=b.new_page();err=[];g.on('pageerror',lambda e:err.append(str(e)))
    g.goto(pathlib.Path('MarkChessBot.html').resolve().as_uri());g.wait_for_timeout(800)
    print(g.evaluate("()=>{cfg.opp='ai';cfg.side='w';cfg.diff=8;cfg.mode='8';cfg.botId=8;cfg.bot=8;newGame();return {opp:cfg.opp,keys:Object.keys(cfg)}}"))
    g.wait_for_timeout(1000)
    for i in range(4):
        r=g.evaluate("()=>{if(isAITurn())return 'ai turn '+S.snapshots.length;const m=allowedMoves()[0];doMove(m);return S.snapshots.length}")
        g.wait_for_timeout(6000);print('after my move',r,'->',g.evaluate("()=>[S.snapshots.length,document.getElementById('telStats').textContent,document.getElementById('telEngine').textContent,snapFen(S.snapshots.at(-1))]"))
    print('errors',err);b.close()
