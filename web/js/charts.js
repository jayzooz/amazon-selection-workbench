/* ECharts wrappers (local echarts.min.js, no CDN). */
(function () {
  const Charts = {};
  Charts._list = [];
  Charts.palette = function () {
    const dark = document.body.classList.contains('dark');
    return {
      dark: dark,
      text: dark ? '#cbd5e1' : '#334155',
      muted: dark ? '#94a3b8' : '#64748b',
      axis: dark ? '#334155' : '#e2e8f0',
      split: dark ? '#1e293b' : '#eef2f7',
      series: ['#6366f1', '#0ea5e9', '#f59e0b', '#10b981', '#f43f5e', '#8b5cf6'],
      tipBg: dark ? '#1e293b' : '#0f172a'
    };
  };
  Charts.disposeAll = function () {
    Charts._list.forEach(c => { try { c.dispose(); } catch (e) { } });
    Charts._list = [];
  };
  Charts.make = function (el, option) {
    const c = echarts.init(el);
    c.setOption(option);
    Charts._list.push(c);
    return c;
  };
  function base(p) {
    return {
      backgroundColor: 'transparent',
      textStyle: { color: p.text, fontFamily: 'Microsoft YaHei, PingFang SC, sans-serif' },
      grid: { left: 12, right: 22, top: 28, bottom: 8, containLabel: true },
      tooltip: {
        backgroundColor: p.tipBg, borderWidth: 0,
        textStyle: { color: '#fff', fontSize: 12 }
      }
    };
  }
  /* horizontal bar: data [{label, value}] */
  Charts.hbar = function (el, data, opt) {
    const p = Charts.palette();
    const o = base(p);
    const rev = data.slice().reverse();
    o.grid.top = 12;
    o.xAxis = { type: 'value', max: (opt && opt.max) || 100, axisLabel: { color: p.muted, fontSize: 11 }, splitLine: { lineStyle: { color: p.split } } };
    o.yAxis = { type: 'category', data: rev.map(d => d.label), axisLabel: { color: p.text, fontSize: 11.5, width: 110, overflow: 'truncate' }, axisLine: { lineStyle: { color: p.axis } }, axisTick: { show: false } };
    o.series = [{
      type: 'bar', data: rev.map(d => d.value), barWidth: 13,
      itemStyle: { borderRadius: [0, 5, 5, 0], color: new echarts.graphic.LinearGradient(0, 0, 1, 0, [{ offset: 0, color: '#818cf8' }, { offset: 1, color: '#4f46e5' }]) },
      label: { show: true, position: 'right', color: p.muted, fontSize: 11, formatter: (params) => Number(params.value).toFixed(1) }
    }];
    return Charts.make(el, o);
  };
  /* vertical bars: labels[], values[] */
  Charts.bars = function (el, labels, values, opt) {
    const p = Charts.palette();
    const o = base(p);
    o.grid.top = 26;
    o.xAxis = { type: 'category', data: labels, axisLabel: { color: p.text, fontSize: 11 }, axisTick: { show: false }, axisLine: { lineStyle: { color: p.axis } } };
    o.yAxis = { type: 'value', max: opt && opt.max, axisLabel: { color: p.muted, fontSize: 11 }, splitLine: { lineStyle: { color: p.split } } };
    o.series = [{
      type: 'bar', data: values, barMaxWidth: 38,
      itemStyle: { borderRadius: [6, 6, 0, 0], color: (opt && opt.color) || '#6366f1' },
      label: { show: true, position: 'top', color: p.muted, fontSize: 11 }
    }];
    const chart = Charts.make(el, o);
    if (opt && opt.onClick) chart.on('click', (params) => opt.onClick(params.dataIndex));
    return chart;
  };
  /* two-series line: dates[], items[], newCounts[] (null ok) */
  Charts.lines = function (el, dates, items, news) {
    const p = Charts.palette();
    const o = base(p);
    o.grid.top = 38;
    o.legend = { top: 0, right: 8, textStyle: { color: p.muted, fontSize: 11 }, itemWidth: 14, itemHeight: 8 };
    o.xAxis = { type: 'category', data: dates, boundaryGap: false, axisLabel: { color: p.muted, fontSize: 11 }, axisLine: { lineStyle: { color: p.axis } } };
    o.yAxis = { type: 'value', axisLabel: { color: p.muted, fontSize: 11 }, splitLine: { lineStyle: { color: p.split } } };
    o.series = [
      { name: '商品数', type: 'line', smooth: true, symbolSize: 6, data: items, lineStyle: { width: 2.5, color: p.series[0] }, itemStyle: { color: p.series[0] }, areaStyle: { color: 'rgba(99,102,241,0.10)' } },
      { name: '新上榜数', type: 'line', smooth: true, symbolSize: 6, data: news, connectNulls: false, lineStyle: { width: 2.5, color: p.series[2] }, itemStyle: { color: p.series[2] } }
    ];
    return Charts.make(el, o);
  };
  /* scatter: points [{price, rating, title}] */
  Charts.scatter = function (el, points) {
    const p = Charts.palette();
    const o = base(p);
    o.grid.top = 16;
    o.tooltip.formatter = (params) => {
      const d = params.data;
      return '价格 $' + Number(d.value[0]).toFixed(2) + '<br>评分 ' + Number(d.value[1]).toFixed(1) + '<br>' + (d.name || '');
    };
    o.xAxis = { type: 'value', name: '价格($)', nameTextStyle: { color: p.muted, fontSize: 11 }, axisLabel: { color: p.muted, fontSize: 11 }, splitLine: { lineStyle: { color: p.split } } };
    o.yAxis = { type: 'value', name: '评分', min: 2.5, max: 5, nameTextStyle: { color: p.muted, fontSize: 11 }, axisLabel: { color: p.muted, fontSize: 11 }, splitLine: { lineStyle: { color: p.split } } };
    o.series = [{
      type: 'scatter', symbolSize: 9,
      itemStyle: { color: 'rgba(99,102,241,0.75)', borderColor: '#4f46e5', borderWidth: 1 },
      data: points.map(pt => ({ value: [pt.price, pt.rating], name: pt.title }))
    }];
    return Charts.make(el, o);
  };
  window.Charts = Charts;
})();
