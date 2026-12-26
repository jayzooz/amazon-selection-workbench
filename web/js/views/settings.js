/* 设置 */
(function () {
  const V = (window.Views = window.Views || {});
  let info = null;

  V.settings = {
    render: async function (el) {
      info = await App.invoke('get_settings');
      window.App.state.threshold = info.settings.threshold;
      const s = info.settings;
      el.innerHTML = '<div class="page-head"><div class="page-title">设置</div><div class="page-desc">当前版本 v' + UI.esc(info.version) + '</div><div class="spacer"></div>' +
        '<button class="btn" onclick="Views.settings.checkUpdate()">检查更新</button></div>' +
        '<div class="card card-pad" style="margin-bottom:12px"><div class="card-title" style="margin-bottom:12px">抓取与数据</div>' +
        '<div class="form-grid">' +
        '<label>每日自动抓取时间</label><input type="time" id="stTime" value="' + UI.esc(s.crawl_time) + '">' +
        '<div class="hint">默认 04:00（错开记忆同步/AI 分析/飞书备份）。软件运行时到点自动抓；若错过则在下次启动后自动补抓（今日已有快照则不重复抓）。全量抓取结束后会自动对失败页重试一轮（空榜单不重试）。</div>' +
        '<label>页间节流（秒）</label><div class="row"><input type="number" id="stThrottle" min="3" max="15" step="1" style="width:90px" value="' + (s.throttle_sec || 6) + '"><span class="muted">秒（3-15，默认 6，实际每页等待 6-10 秒；连续验证码自动退避）</span></div>' +
        '<div class="hint">增大节流可降低 Amazon 验证码拦截概率，但会延长全量抓取耗时。详情页直连偶发 HTTP 503 时商品数据仍取自快照正常展示。</div>' +
        '<label>抓取代理</label><div class="row"><input type="text" id="stProxy" style="flex:1;min-width:260px" value="' + UI.esc(s.crawl_proxy === undefined ? 'http://127.0.0.1:7890' : (s.crawl_proxy || '')) + '" placeholder="http://127.0.0.1:7890（留空=直连）">' +
        '<button class="btn small" onclick="Views.settings.probeProxy()">测试连通</button></div>' +
        '<div class="hint">抓取走此代理（默认 FlClash 7890，海外出口避免风控；留空则直连）。每次抓取前自动探测，代理/网络不可用立刻提示并中止，避免空跑 80 页。改完点「保存设置」生效。</div>' +
        '<label>自动抓取今日数据</label><div class="row"><label class="row" style="gap:6px"><input type="checkbox" id="stAuto" ' + (s.auto_crawl ? 'checked' : '') + '> 到点自动抓取今日数据</label></div>' +
        '<div class="hint">关闭后仍可随时点击顶部「刷新数据」手动抓取。</div>' +
        '<label>数据目录</label><div class="row"><input type="text" id="stDir" style="flex:1;min-width:320px" value="' + UI.esc(info.data_dir) + '" placeholder="' + UI.esc(info.default_data_dir) + '">' +
        '<button class="btn small" onclick="Views.settings.resetDir()">恢复默认</button></div>' +
        '<div class="hint">默认 ' + UI.esc(info.default_data_dir) + '（%APPDATA% 下应用目录）。快照、详情缓存、选品池、导出与报告都存放在该目录的 data 子目录中；改目录不会搬迁已有数据。</div>' +
        '<label>潜力分达标阈值</label><div class="row"><input type="number" id="stThreshold" min="0" max="100" step="1" style="width:90px" value="' + s.threshold + '"><span class="muted">分（0-100，默认 70）</span></div>' +
        '<div class="hint">看板「达标商品数」与报告中的达标判断使用该阈值；同时用于选品池「仅达标」筛选。</div>' +
        '<label>更新源地址（可留空；多个镜像用分号 ; 分隔，默认源自动兜底）</label><input type="text" id="stEndpoint" value="' + UI.esc(s.update_endpoint || '') + '" placeholder="' + UI.esc(info.default_endpoint) + '">' +
        '<div class="hint">留空或直连 GitHub 失败会自动重试 2 次。访问不畅时可填镜像地址（多个用 ; 分隔、需提供相同格式的 latest.json 与安装包），默认源始终兜底。</div>' +
        '</div><div class="row" style="margin-top:16px"><button class="btn primary" onclick="Views.settings.save()">保存设置</button>' +
        '<span class="muted" style="font-size:12px">安装目录：' + UI.esc(info.base_dir) + '</span></div></div>' +

        '<div class="card card-pad" style="margin-bottom:12px"><div class="card-title" style="margin-bottom:10px">关于与更新</div>' +
        '<div class="kv" style="max-width:760px">' +
        '<div class="k">当前版本</div><div><b>v' + UI.esc(info.version) + '</b></div>' +
        '<div class="k">更新方式</div><div>Tauri Updater（GitHub Releases，签名校验）</div>' +
        '<div class="k">默认更新源</div><div style="word-break:break-all">' + UI.esc(info.default_endpoint) + '</div>' +
        '<div class="k">检查策略</div><div>启动后后台自动检查一次；发现新版本弹窗确认后下载安装并重启</div>' +
        '</div><div class="row" style="margin-top:12px"><button class="btn" onclick="Views.settings.checkUpdate()">立即检查更新</button>' +
        '<button class="btn ghost" onclick="Views.settings.showLog(\'crawl\')">查看抓取日志</button>' +
        '<button class="btn ghost" onclick="Views.settings.showLog(\'update\')">查看更新日志</button>' +
        '<button class="btn ghost" onclick="Views.settings.showLog(\'app\')">查看应用日志</button></div></div>' +

        '<div class="card card-pad"><div class="card-title" style="margin-bottom:8px">潜力分规则（满分 100，权重与公式）</div>' +
        '<div class="table-wrap"><table class="tb"><thead><tr><th>维度</th><th>权重</th><th>规则</th></tr></thead><tbody>' +
        [['榜单排名', 30, '1 - (名次-1)/30：第 1 名满分，第 30 名 0 分'],
         ['评分', 15, '(评分-3.5)/1.5：5.0 满分，3.5 及以下 0 分；缺失按 0.5'],
         ['评论热度', 10, 'log10(评论数+1)/5：1 万条约 0.8，10 万条满分；缺失按 0.15'],
         ['评论甜区', 10, '50-2000 条 1.0；20-49 条 0.7；2001-5000 条 0.6；不足 20 条 0.35；超过 5000 条 0.2'],
         ['价格带', 15, '15-60 美元 1.0；8-15 或 60-120 美元 0.6；其余 0.25；缺失按 0.5'],
         ['新品榜', 10, '在 New Releases 新品榜 1.0；否则 0.25'],
         ['offer 数', 10, '1 个 0.35；2-3 个 0.65；4-9 个 0.85；10 个及以上 1.0；未知 0.5'],
         ['排名变化', 10, '有历史：升 20 名及以上 1.0，每降 40 名减 1；新上榜 0.75；无历史 0.5']].map(function (r) {
          return '<tr><td>' + r[0] + '</td><td>' + r[1] + '%</td><td>' + r[2] + '</td></tr>';
        }).join('') +
        '</tbody></table></div><div class="muted" style="font-size:12px;margin-top:8px">说明：榜单排名只代表相对热度，不等于销量；评分是启发式排序工具。</div></div>';
    }
  };

  V.settings.resetDir = function () {
    const inp = document.getElementById('stDir');
    if (inp) inp.value = info.default_data_dir;
  };

  V.settings.probeProxy = async function () {
    UI.toast('正在测试当前已保存的代理/网络...', '');
    try {
      const r = await App.invoke('probe_crawl_proxy');
      UI.modal(r.ready ? '连通正常' : '连通失败', '<div style="line-height:1.7">' + UI.esc(r.hint) + '</div>' +
        '<div class="muted" style="margin-top:8px;font-size:12px">注意：测试的是已保存的设置；若刚改了代理地址，请先点「保存设置」再测试。</div>',
        [{ text: '知道了', cls: 'primary' }]);
    } catch (e) {
      UI.toast('测试失败：' + String(e), 'error');
    }
  };

  V.settings.save = async function () {
    try {
      const dir = document.getElementById('stDir').value.trim();
      const ep = document.getElementById('stEndpoint').value.trim();
      const px = document.getElementById('stProxy').value.trim();
      const body = {
        crawl_time: document.getElementById('stTime').value,
        data_dir: (dir && dir !== info.default_data_dir) ? dir : null,
        threshold: Number(document.getElementById('stThreshold').value),
        update_endpoint: ep ? ep : null,
        auto_crawl: document.getElementById('stAuto').checked,
        throttle_sec: Number(document.getElementById('stThrottle').value),
        crawl_proxy: px ? px : null
      };
      info = await App.invoke('save_settings', { settings: body });
      App.state.threshold = info.settings.threshold;
      UI.toast('设置已保存', 'ok');
      V.settings.render(document.getElementById('content'));
    } catch (e) {
      UI.toast('保存失败：' + e, 'error');
    }
  };

  V.settings.checkUpdate = async function () {
    try {
      const u = await App.invoke('check_update');
      if (!u) { UI.toast('当前已是最新版本 v' + info.version, 'ok'); return; }
      App.promptUpdate(u);
    } catch (e) {
      UI.toast(String(e), 'error');
    }
  };

  V.settings.showLog = async function (kind) {
    const lines = await App.invoke('get_logs', { kind: kind });
    const title = kind === 'crawl' ? '抓取日志（最近 200 行）' : (kind === 'update' ? '更新日志（最近 200 行）' : '应用日志（最近 200 行）');
    UI.modal(title, '<div class="log-box" style="max-height:52vh">' + UI.esc(lines.length ? lines.join('\n') : '暂无日志') + '</div>', [{ text: '关闭', cls: 'primary' }], true);
  };
})();
