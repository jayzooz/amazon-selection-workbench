/* 选品池 */
(function () {
  const V = (window.Views = window.Views || {});
  let rows = [];
  const F = { q: '', pri: '', passed: false };

  function filtered() {
    const out = [];
    for (let i = 0; i < rows.length; i++) {
      const r = rows[i];
      if (F.pri && r.priority !== F.pri) continue;
      if (F.passed && (r.score === null || r.score < window.App.state.threshold)) continue;
      if (F.q) {
        const q = F.q.toLowerCase();
        const hay = (String(r.title || '') + ' ' + r.asin + ' ' + String(r.note || '')).toLowerCase();
        if (hay.indexOf(q) < 0) continue;
      }
      out.push(r);
    }
    return out;
  }

  V.watch = {
    render: async function (el) {
      el.innerHTML = '<div id="watchBody"><div class="card card-pad"><div class="muted">加载中...</div></div></div>';
      await reload();
    }
  };

  async function reload() {
    rows = await window.App.invoke('get_watchlist');
    draw();
  }
  window.Views.watch.reload = reload;

  function draw() {
    const body = document.getElementById('watchBody');
    if (!body) return;
    const list = filtered();
    let h = '<div class="page-head"><div class="page-title">选品池</div><div class="page-desc">已加入 ' + rows.length + ' 个商品 · 备注和优先级改动自动保存</div><div class="spacer"></div>' +
      '<button class="btn" onclick="Views.watch.exportCsv()">导出 CSV</button>' +
      '<button class="btn primary" onclick="Views.watch.exportXlsx()">导出 Excel</button></div>';
    h += '<div class="card"><div class="filter-row">' +
      '<input type="text" placeholder="搜索标题 / ASIN / 备注" value="' + UI.esc(F.q) + '" onchange="Views.watch.setQ(this.value)" style="width:220px">' +
      '<select onchange="Views.watch.setPri(this.value)"><option value="">全部优先级</option>' +
      '<option value="A" ' + (F.pri === 'A' ? 'selected' : '') + '>A 优先</option>' +
      '<option value="B" ' + (F.pri === 'B' ? 'selected' : '') + '>B 关注</option>' +
      '<option value="C" ' + (F.pri === 'C' ? 'selected' : '') + '>C 观察</option></select>' +
      '<label class="row" style="gap:4px;font-size:12.5px"><input type="checkbox" ' + (F.passed ? 'checked' : '') + ' onchange="Views.watch.setPassed(this.checked)"> 仅达标（潜力分 ≥ ' + window.App.state.threshold + '）</label>' +
      '<span class="muted" style="margin-left:auto;font-size:12px">筛选后 ' + list.length + ' 条</span></div>';
    if (!list.length) {
      h += UI.empty(rows.length ? '没有符合筛选条件的商品' : '选品池还是空的：在「今日看板」或「单品详情」点击「+ 加入选品池」') + '</div>';
      body.innerHTML = h;
      return;
    }
    h += '<div class="table-wrap" style="padding:0 8px 8px"><table class="tb"><thead><tr><th>优先级</th><th>图片</th><th>商品</th><th>类目</th><th>价格（加入时 / 现在）</th><th>评分（加入时 / 现在）</th><th>评论数</th><th>潜力分</th><th>变化</th><th>备注</th><th></th></tr></thead><tbody>';
    for (let i = 0; i < list.length; i++) {
      const r = list[i];
      h += '<tr>' +
        '<td><select onchange="Views.watch.setRowPri(\'' + UI.esc(r.asin) + '\',this.value)">' +
        ['A', 'B', 'C'].map(function (p) { return '<option value="' + p + '" ' + (r.priority === p ? 'selected' : '') + '>' + p + '</option>'; }).join('') + '</select></td>' +
        '<td>' + UI.img(r.image, 'thumb') + '</td>' +
        '<td><div class="t-title" style="max-width:260px" title="' + UI.esc(r.title) + '">' + UI.esc(r.title) + '</div>' +
        '<a class="muted" style="font-size:11px;cursor:pointer" onclick="App.go(\'detail\',{asin:\'' + UI.esc(r.asin) + '\'})">' + UI.esc(r.asin) + ' · 查看详情</a></td>' +
        '<td>' + UI.esc(r.category_zh || '—') + '</td>' +
        '<td>' + UI.priceText(r.price_at_add) + ' / <b>' + (r.missing_latest ? '<span class="muted">不在最新快照</span>' : UI.price(r.cur_price)) + '</b></td>' +
        '<td>' + UI.ratingText(r.rating_at_add) + ' / <b>' + (r.missing_latest ? '—' : UI.rating(r.cur_rating)) + '</b></td>' +
        '<td>' + (r.missing_latest ? '—' : UI.num(r.cur_reviews)) + '</td>' +
        '<td class="score">' + (r.score === null ? '—' : UI.score(r.score)) + '</td>' +
        '<td>' + UI.changeHtml(r.change_text) + '</td>' +
        '<td><input type="text" value="' + UI.esc(r.note) + '" placeholder="备注..." style="width:120px" onchange="Views.watch.setNote(\'' + UI.esc(r.asin) + '\',this.value)"></td>' +
        '<td><button class="btn small danger" onclick="Views.watch.remove(\'' + UI.esc(r.asin) + '\')">移除</button></td></tr>';
    }
    h += '</tbody></table></div></div>';
    body.innerHTML = h;
  }

  function priOf(asin) {
    for (let i = 0; i < rows.length; i++) if (rows[i].asin === asin) return rows[i].priority;
    return 'B';
  }
  function noteOf(asin) {
    for (let i = 0; i < rows.length; i++) if (rows[i].asin === asin) return rows[i].note || '';
    return '';
  }

  V.watch.setQ = function (v) { F.q = v.trim(); draw(); };
  V.watch.setPri = function (v) { F.pri = v; draw(); };
  V.watch.setPassed = function (c) { F.passed = c; draw(); };

  V.watch.setRowPri = async function (asin, v) {
    const r = await App.invoke('watch_update', { asin: asin, priority: v, note: noteOf(asin) });
    rows = r; draw(); UI.toast('优先级已更新', 'ok');
  };

  V.watch.setNote = async function (asin, v) {
    const r = await App.invoke('watch_update', { asin: asin, priority: priOf(asin), note: v });
    rows = r; UI.toast('备注已保存', 'ok');
  };

  V.watch.remove = async function (asin) {
    const r = await App.invoke('watch_remove', { asin: asin });
    rows = r; draw(); UI.toast('已移出选品池', 'ok');
  };

  function exportRecords() {
    const out = [];
    const list = filtered();
    for (let i = 0; i < list.length; i++) {
      const r = list[i];
      out.push({
        '优先级': r.priority,
        'ASIN': r.asin,
        '标题': r.title,
        '类目': r.category_zh || '',
        '当前价格($)': r.cur_price === null ? '未知' : Number(r.cur_price).toFixed(2),
        '加入时价格($)': r.price_at_add === null ? '未知' : Number(r.price_at_add).toFixed(2),
        '当前评分': r.cur_rating === null ? '未知' : r.cur_rating,
        '加入时评分': r.rating_at_add === null ? '未知' : r.rating_at_add,
        '当前评论数': r.cur_reviews === null ? '未知' : r.cur_reviews,
        '潜力分': r.score === null ? '未知' : r.score,
        '榜单变化': r.change_text || '',
        '标签': (r.tags || []).join(' / '),
        '备注': r.note || '',
        '加入时间': r.added_at || ''
      });
    }
    return out;
  }

  function afterExport(res) {
    UI.modal('导出成功', '<div>文件已保存到：</div><div class="kbd" style="display:block;padding:8px;margin-top:8px;word-break:break-all">' + UI.esc(res.path) + '</div>',
      [{ text: '打开所在文件夹', onClick: function () { App.openPath(App.dirname(res.path)); } }, { text: '好的', cls: 'primary' }]);
  }

  V.watch.exportCsv = async function () {
    try {
      const recs = exportRecords();
      if (!recs.length) { UI.toast('没有可导出的商品', 'error'); return; }
      const ws = XLSX.utils.json_to_sheet(recs);
      const csv = XLSX.utils.sheet_to_csv(ws);
      const b64 = btoa(unescape(encodeURIComponent('\uFEFF' + csv)));
      const res = await App.invoke('save_export', { filename: '选品池_' + App.today() + '.csv', base64Data: b64 });
      afterExport(res);
    } catch (e) { UI.toast('导出失败：' + e, 'error'); }
  };

  V.watch.exportXlsx = async function () {
    try {
      const recs = exportRecords();
      if (!recs.length) { UI.toast('没有可导出的商品', 'error'); return; }
      const ws = XLSX.utils.json_to_sheet(recs);
      ws['!cols'] = [{ wch: 6 }, { wch: 13 }, { wch: 50 }, { wch: 14 }, { wch: 12 }, { wch: 12 }, { wch: 9 }, { wch: 9 }, { wch: 10 }, { wch: 8 }, { wch: 8 }, { wch: 18 }, { wch: 24 }, { wch: 16 }];
      const wb = XLSX.utils.book_new();
      XLSX.utils.book_append_sheet(wb, ws, '选品池');
      const b64 = XLSX.write(wb, { bookType: 'xlsx', type: 'base64' });
      const res = await App.invoke('save_export', { filename: '选品池_' + App.today() + '.xlsx', base64Data: b64 });
      afterExport(res);
    } catch (e) { UI.toast('导出失败：' + e, 'error'); }
  };
})();
