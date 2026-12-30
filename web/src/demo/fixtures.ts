import type { LabSite } from '../dispatchLab'
// Local examples follow the same six station IDs as the built-in campus model.
const stations: [string, string, number, number, number][] = [
  ['东区', '东苑驿站', 540, 246, 3],
  ['同大', '邮政韵达联合站', 72, 55, 1],
  ['西区', '菜鸟驿站', 90, 55, 1],
  ['同大', '京东快递', 54, 23, 1],
  ['同大', '顺丰速运', 54, 19, 1],
  ['西区', '申通拼多多驿站', 54, 48, 1],
]
export const sites: LabSite[] = stations.map(([campus, name, capacity, used, staff], index) => ({
  id: index + 1,
  campus,
  name,
  capacity,
  used,
  staff,
  waiting: 0,
  incoming: 0,
  outgoing: 0,
}))
