/* 选品报告 */
(function () {
  const V = (window.Views = window.Views || {});
  let last = null;

  V.report = {
    render: async function (el) {
      el.innerHTML = '<div class="page-head"><div class="page-title">选品报告</div><div class="page-desc">按规则由当日快照数字生成，不含大模型自由发挥</div><div class="spacer"></div>' +
        '<button class="btn" onclick="Views.report.gen()">重新生成</button></div>' +
        '<div class="card card-pad" id="reportBar"><div class="muted">正在生成当日报告...</div></div>' +
        '<div class="card" style="margin-top:12px;padding:10px"><iframe class="report-frame" id="reportFrame"></iframe></div>';
      await gen();
    }
  };

  async function gen() {
    const bar = document.getElementById('reportBar');
    const frame = document.getElementById('reportFrame');
    if (!bar) return;
    try {
      const r = await App.invoke('generate_report');
      last = r;
      const btn = function (text, fn) { return '<button class="btn small" onclick="' + fn + '">' + text + '</button>'; };
      bar.innerHTML = '<div class="row"><div class="card-title">' + UI.esc(r.date) + ' 每日选品报告</div>' +
        '<span class="muted" style="font-size:12px">生成时间 ' + UI.esc(r.generated_at) + '</span><div class="spacer"></div>' +
        btn('打开 HTML 报告', 'Views.report.openHtml()') + btn('打开 Markdown', 'Views.report.openMd()') + btn('打开所在文件夹', 'Views.report.openDir()') + '</div>' +
        '<div class="muted" style="font-size:11.5px;margin-top:6px;word-break:break-all">' + UI.esc(r.html_path) + '</div>';
      if (frame) frame.srcdoc = r.html;
    } catch (e) {
      bar.innerHTML = '<div class="banner">' + UI.esc(String(e)) + '</div>';
    }
  }

  V.report.gen = gen;
  V.report.openHtml = function () { if (last) App.openPath(last.html_path); };
  V.report.openMd = function () { if (last) App.openPath(last.md_path); };
  V.report.openDir = function () { if (last) App.openPath(App.dirname(last.html_path)); };
})();
