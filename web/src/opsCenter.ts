import { recommend, routeKey, overload, type LabSite, type Distances } from './dispatchLab'
import { loadCampusMap, roadBetween, sitePoint } from './deliveryRoute'
import { clock } from './station'

interface Day {
  captured?: string
  date: string
  received: number
  picked: number
  visits: number
  incoming: number
  outgoing: number
  closed: number
  net: number
  outside: number
}
type Peak = { start: number; end: number; visits: number; needed: number; scheduled: number; gap: number }
export interface Site extends Omit<LabSite, 'staff'> {
  issues: number
  discrepancies: number
  late: number
  slow: number
  forecast: {
    samples: number
    total: number | null
    afternoon: number | null
    mae: number | null
    weekday: boolean
    people: number | null
    peak: Peak | null
  }
  daily: Day[]
}
export interface Brief {
  at: string
  tomorrow: string
  sites: Site[]
  stock: { site: number; carrier: string; quantity: number }[]
}
export const windowName = (peak: Peak) => clock(peak.start) + '–' + clock(peak.end)
export const label = (b: Brief, id: number) => b.sites.find((s) => s.id === id)?.name || '站点已调整'
export function history(b: Brief) {
  return b.sites[0].daily.map(({ date }, index) => {
    const total = (key: Exclude<keyof Day, 'date' | 'captured'>) =>
      b.sites.reduce((sum, s) => sum + s.daily[index][key], 0)
    const saved = b.sites.filter((s) => s.daily[index].captured).length
    const source = !index
      ? '今日实时'
      : saved === b.sites.length
        ? '已归档'
        : saved
          ? '部分按流水重建'
          : '按流水重建'
    return {
      date,
      source,
      received: total('received'),
      picked: total('picked'),
      visits: total('visits'),
      net: total('net'),
      outside: total('outside'),
      closed: total('closed'),
    }
  })
}

// Use the selected day alone: no current capacity, queue, or staff figures are
// applied retroactively to a date whose operational state may have changed.
export function review(b: Brief, index: number) {
  const lines: string[] = []
  for (const s of b.sites) {
    const d = s.daily[index]
    if (d.outside)
      lines.push(s.name + ' 在营业时段外有 ' + d.outside + ' 件签收记录，请核对临时延时营业和交接记录。')
    if (d.closed) lines.push(s.name + ' 有 ' + d.closed + ' 件异常出库，请核对处理单。')
    if (d.net > 0) lines.push(s.name + ' 当天库存净增 ' + d.net + ' 件，建议核对后续库位周转。')
  }
  return lines
}

export interface Alert {
  site: number
  title: string
  body: string
  page: 'lab' | 'issues' | 'warehouse' | 'network' | 'audit' | 'assistant'
  focus: string
}
export function warnings(b: Brief) {
  const items: Alert[] = []
  for (const s of b.sites) {
    const add = (title: string, body: string, page: Alert['page'], focus = 'site:' + s.id) =>
      items.push({ site: s.id, title, body, page, focus })
    if (s.discrepancies)
      add('盘点差异', s.discrepancies + ' 个货架最近一次盘点有差异，请复核实物。', 'warehouse')
    if (s.issues) add('未结异常', s.issues + ' 件异常尚未结案，请核对交接记录。', 'issues', '')
    if (s.used >= s.capacity * 0.85 || overload(s) > 0)
      add(
        '容量预警',
        '在库 ' + s.used + ' / ' + s.capacity + ' 件，在途调入 ' + s.incoming + ' 件。',
        'lab',
      )
    if (s.daily[0].outside)
      add(
        '非营业时段取件',
        '今天有 ' + s.daily[0].outside + ' 件，请核对延时服务和实际营业时间。',
        'audit',
        '',
      )
    if (s.late)
      add(
        '超期未取',
        s.late + ' 件可自取包裹已超过 72 小时，可核对催取名单。',
        'assistant',
        'remind:' + s.id,
      )
    if (s.slow)
      add('工单跟进', s.slow + ' 张工单已超过 24 小时未办结。', 'network', 'site:' + s.id + ':tickets')
  }
  return items
}

// Uses the same campus road graph and load policy as DispatchLab. Keep the
// stock grouped by carrier to avoid transferring any recipient details.
export async function routing(b: Brief) {
  await loadCampusMap()
  const sites = b.sites.map((s) => ({ ...s, staff: 0 }))
  const distances: Distances = new Map()
  for (const from of sites.filter((s) => overload(s) > 0)) {
    for (const to of sites) {
      if (from.id === to.id) continue
      const path = roadBetween(sitePoint(from.id), sitePoint(to.id))
      if (path.length <= 1) continue
      distances.set(
        routeKey(from.id, to.id),
        Math.ceil(
          path.reduce(
            (n, [x, y], i) => n + (i ? Math.hypot(x - path[i - 1][0], y - path[i - 1][1]) : 0),
            0,
          ),
        ),
      )
    }
  }
  const inventory: Record<number, Brief['stock']> = {}
  for (const p of b.stock) (inventory[p.site] ??= []).push(p)
  return recommend(sites, inventory, distances, { maxMeters: 2400, sameArea: false, accepts: {} })
}

export type Plan = Awaited<ReturnType<typeof routing>>
const escape = (s: string) =>
  s
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;')
export function report(b: Brief, i: number, plan: Plan | undefined) {
  const days = history(b)
  const day = days[i]
  const max = Math.max(...b.sites.map((s) => s.daily[i].received), 1)
  const warningsNow = warnings(b)
  const entry = (name: string, t: string) =>
    '<li><strong>' + escape(name) + '</strong>　' + escape(t) + '</li>'
  const alerts =
    warningsNow.map((a) => entry(label(b, a.site), a.title + ' · ' + a.body)).join('') ||
    '没有触发当前预警规则。'
  const transfers = plan?.after.paths
    .map((p) =>
      entry(
        label(b, p.from) + ' → ' + label(b, p.to),
        p.carrier + ' ' + p.count + ' 件 · 约 ' + p.meters + ' 米',
      ),
    )
    .join('')
  const forecast = b.sites
    .map((s) => {
      const f = s.forecast,
        p = f.peak
      return entry(
        s.name,
        '全天到件 ' +
          (f.total ?? '—') +
          ' 件 · 下午 ' +
          (f.afternoon ?? '—') +
          ' 件 · 到站 ' +
          (f.people ?? '—') +
          ' 人 · ' +
          (p ? windowName(p) + ' 建议 ' + p.needed + ' 人，已排 ' + p.scheduled + ' 人' : '暂无明确高峰'),
      )
    })
    .join('')
  const past = review(b, i)
    .map((m) => '<li>' + escape(m) + '</li>')
    .join('')
  const live =
    i === 0
      ? '<h2>当前预警与跟进建议</h2><ul>' +
        alerts +
        '</ul><h2>建议调拨</h2><ul>' +
        (transfers || (plan ? '暂无合适路线' : '暂未获取路网')) +
        '</ul><p>调拨仅为测算，请核对品牌、尺寸和接收能力，未更改库存。</p><h2>' +
        b.tomorrow +
        ' 到件与排班建议</h2><ul>' +
        forecast +
        '</ul><p>下午为 12 至 18 时。破折号表示样本不足。取件按每人次 3 分钟测算，缺岗建议需人工核实。</p>'
      : '<h2>当日复核建议</h2><ul>' +
        (past || '<li>当日未发现时段外签收、异常出库或库存净增。</li>') +
        '</ul>'
  const rows = b.sites
    .map((s) => {
      const d = s.daily[i]
      return (
        '<tr><th>' +
        escape(s.campus + ' · ' + s.name) +
        '</th><td><b style="width:' +
        Math.round((100 * d.received) / max) +
        '%"></b>' +
        d.received +
        '</td><td>' +
        d.picked +
        '</td><td>' +
        d.visits +
        '</td><td>' +
        d.net +
        '</td><td>' +
        d.outside +
        '</td></tr>'
      )
    })
    .join('')
  const title = '栖递 · 全校运营日报 ' + day.date
  const content =
    '<!doctype html><html lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src &#39;none&#39;; style-src &#39;unsafe-inline&#39;"><title>' +
    title +
    '</title><style>body{font:15px/1.75 system-ui;color:#23334b;margin:4% auto;max-width:890px;padding:20px}h1{font-size:clamp(24px,4vw,38px)}h2{font-size:19px;margin:30px 0 8px}p{color:#526583}header{padding:16px;background:#edf5ff;color:#0758b3;border-radius:14px}section{overflow:auto}table{width:100%;border-collapse:collapse;min-width:600px}th,td{text-align:left;padding:10px;border-bottom:1px solid #e5edf7}td{position:relative}b{position:absolute;inset:15% 0;background:#72b4ff33;border-radius:6px}li{padding:3px}ul{padding-left:20px}</style><body><h1>' +
    title +
    '</h1><p>北京时间 · 按 ' +
    b.at.slice(0, 16).replace('T', ' ') +
    ' 的记录生成' +
    (i ? ' · ' + day.source : ' · 今日尚未结束') +
    '</p><header>首次入库 ' +
    day.received +
    ' 件　签收 ' +
    day.picked +
    ' 件　到站 ' +
    day.visits +
    ' 人次　净变化 ' +
    day.net +
    ' 件</header><section><table><thead><tr><th>站点</th><th>到件</th><th>签收</th><th>到站</th><th>净变化</th><th>时段外取件</th></tr></thead><tbody>' +
    rows +
    '</tbody></table></section><p>到站按站点和日期去重后相加。时段外取件按当前营业时间核对，排除宿舍配送和快递柜，请复核临时延时营业等情况。</p>' +
    live +
    '</body></html>'
  const link = document.createElement('a')
  link.href = URL.createObjectURL(new Blob([content], { type: 'text/html;charset=utf-8' }))
  link.download = '栖递-全校日报-' + day.date + '.html'
  link.click()
  window.setTimeout(() => URL.revokeObjectURL(link.href), 2000)
}
