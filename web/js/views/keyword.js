/* 关键词研究（v0.5.0）：Amazon 搜索联想长尾词 + 本地标题词，搜索量/竞争度为估算分档 */
(function () {
  const V = (window.Views = window.Views || {});
  let last = null;
  let lastInput = '';

  V.keyword = {
    render: function (el, params) {
      const init = (params && params.input) ? params.input : '';
      el.innerHTML =
        '<div class="page-head"><div class="page-title">关键词研究</div><div class="page-desc">Amazon 搜索联想长尾词 + 商品标题词 · 搜索量无官方接口，均为估算分档</div><div class="spacer"></div>' +
        '<button class="btn" onclick="Views.keyword.exportCsv()">导出 CSV</button></div>' +
        '<div class="card card-pad" style="margin-bottom:12px">' +
          '<div class="row" style="gap:8px;flex-wrap:wrap">' +
            '<input type="text" id="kwInput" style="flex:1;min-width:260px" placeholder="输入 ASIN（如 B0FKH85DPY）或关键词（如 tote bag）" value="' + UI.esc(init) + '" onkeydown="if(event.key===\'Enter\')Views.keyword.run()">' +
            '<button class="btn primary" onclick="Views.keyword.run()">开始研究</button>' +
          '</div>' +
          '<div class="hint" style="margin-top:8px">输入 ASIN 时取其标题词 + 搜索联想；输入关键词时直接以该词 + 常见修饰词做联想扩展。数据源直连 Amazon 搜索联想接口，无需代理。搜索量/竞争度均为估算分档（高/中/低），Amazon 无官方公开搜索量接口，不代表真实搜索量。</div>' +
        '</div>' +
        '<div class="card card-pad" id="kwBody"><div class="muted">输入 ASIN 或关键词，点「开始研究」生成关键词表。</div></div>';
      if (init) V.keyword.run();
    },

    run: async function () {
      const inp = document.getElementById('kwInput');
      const body = document.getElementById('kwBody');
      if (!inp || !body) return;
      const q = inp.value.trim();
      if (!q) { UI.toast('请输入 ASIN 或关键词', 'error'); return; }
      lastInput = q;
      body.innerHTML = '<div class="muted">正在从 Amazon 搜索联想抓取长尾词（约 5-15 秒）...</div>';
      try {
        const r = await window.App.invoke('keyword_research', { input: q });
        const d = r.result || r;
        last = d;
        renderTable(body, d);
        UI.toast('找到 ' + (d.count || 0) + ' 个关键词', 'ok');
      } catch (e) {
        body.innerHTML = '<div class="muted">' + UI.esc(String(e)) + '</div>';
        UI.toast('关键词研究失败：' + String(e), 'error');
      }
    },

    exportCsv: function () {
      if (!last || !(last.items || []).length) { UI.toast('请先研究出关键词表', 'error'); return; }
      const head = ['关键词', '搜索量估算', '竞争度估算', '建议用途', '联想命中次数', '来源'];
      const esc = s => '"' + String(s == null ? '' : s).replace(/"/g, '""') + '"';
      const lines = [head.map(esc).join(',')];
      (last.items || []).forEach(function (x) {
        lines.push([x.keyword, x.volume_tier, x.competition, x.usage, x.seed_hits, x.source].map(esc).join(','));
      });
      const blob = new Blob(['\ufeff' + lines.join('\r\n')], { type: 'text/csv;charset=utf-8' });
      const a = document.createElement('a');
      a.href = URL.createObjectURL(blob);
      a.download = 'keywords_' + (last.input || 'export').replace(/[^a-zA-Z0-9_-]/g, '_') + '_' + (last.date || '') + '.csv';
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      URL.revokeObjectURL(a.href);
      UI.toast('CSV 已导出', 'ok');
    }
  };

  function renderTable(body, d) {
    const items = d.items || [];
    const tierColor = t => (String(t).startsWith('高') ? '#d9534f' : (String(t).startsWith('中') ? '#e8a33d' : '#4caf50'));
    let h = '<div class="row" style="margin-bottom:8px;gap:8px;flex-wrap:wrap">' +
      '<div class="card-title">关键词表 · ' + UI.esc(d.input) + '</div>' +
      '<span class="muted" style="font-size:12px">共 ' + items.length + ' 词 · ' + UI.esc(d.source_note || '') + ' · 联想成功 ' + (d.api_calls_ok || 0) + '/' + (d.api_calls_total || 0) + ' 次</span></div>' +
      '<div class="banner" style="margin-bottom:10px">' + UI.esc(d.disclaimer || '') + '</div>';
    if (!items.length) {
      h += '<div class="muted">未抓到关键词（Amazon 联想接口可能临时不可用），请稍后重试或换个词。</div>';
      body.innerHTML = h;
      return;
    }
    h += '<div class="table-wrap"><table class="tb"><thead><tr><th>关键词</th><th>搜索量（估算）</th><th>竞争度（估算）</th><th>建议用途</th><th>来源</th></tr></thead><tbody>';
    items.forEach(function (x) {
      h += '<tr><td><b>' + UI.esc(x.keyword) + '</b></td>' +
        '<td style="color:' + tierColor(x.volume_tier) + '">' + UI.esc(x.volume_tier) + '</td>' +
        '<td style="color:' + tierColor(x.competition) + '">' + UI.esc(x.competition) + '</td>' +
        '<td class="muted">' + UI.esc(x.usage) + '</td>' +
        '<td class="muted">' + UI.esc(x.source) + '</td></tr>';
    });
    h += '</tbody></table></div>';
    body.innerHTML = h;
  }
})();
