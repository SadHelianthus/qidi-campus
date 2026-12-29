import { reactive } from 'vue'
import { type Parcel } from './store'

export const parcelStatus = {
  stored: { label: '待取件', color: 'orange' },
  pending: { label: '待入库', color: 'blue' },
  picked: { label: '已取件', color: 'green' },
  closed: { label: '异常出库', color: 'red' },
}
export type ParcelView = 'detail' | 'create' | 'edit' | 'pickup' | 'delete' | 'shelve' | ''
export const panel = reactive<{ view: ParcelView; item?: Parcel }>({ view: '' })
export function showParcel(view: ParcelView, item?: Parcel) {
  panel.item = item
  panel.view = view
}
export function overdue(parcel: Parcel) {
  return (
    parcel.status === 'stored' &&
    parcel.receivedAt &&
    Date.now() - Date.parse(parcel.receivedAt) > 72 * 3600000
  )
}
