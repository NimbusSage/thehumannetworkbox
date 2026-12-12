import { useEffect, useRef, type MutableRefObject } from 'react'
import type { WorldState } from '../../shared/types'
import type { MapCamera, MapSize } from './camera-controls'
import { markerScreenPoint } from './fallen-marker-position'
import './world-map.css'

/** A marker this far outside the view is not placed on screen at all. */
const EDGE_PAD = 24

interface Props {
  world: WorldState
  cameraRef: MutableRefObject<MapCamera>
  viewport: MapSize
}

/**
 * Sky fleet marks on the map (slice 8). Like the fallen tribe marks,
 * each satellite is a small screen element that follows the camera.
 * This layer sits outside the game canvas, so it shows on the GPU
 * map path and on the 2D fallback path. The mark sits near the ground
 * site, shifted by the ring angle. It is a visual stand-in only.
 * No game rule reads this position.
 */
export function SatelliteMarkers({ world, cameraRef, viewport }: Props) {
  const ox = world.grid.origin_x ?? 0
  const oy = world.grid.origin_y ?? 0
  const sats = world.network_companies?.satellites ?? []
  const boxes = useRef(new Map<string, HTMLDivElement>())
  const latest = useRef({ sats, ox, oy, viewport })
  latest.current = { sats, ox, oy, viewport }

  useEffect(() => {
    let frame = 0
    const place = () => {
      const { sats: now, ox: x0, oy: y0, viewport: view } = latest.current
      now.forEach((s, i) => {
        const el = boxes.current.get(`${s.company_id}-${s.kind}-${i}`)
        if (!el) return
        const rad = (((s.angle_deg % 360) * Math.PI) / 180)
        const reach = Math.max(1, Math.min(3, Math.round((s.coverage ?? 0) / 48)))
        const gx = (s.ground_x ?? 0) + Math.round(Math.cos(rad) * reach)
        const gy = (s.ground_y ?? 0) + Math.round(Math.sin(rad) * reach * 0.5) - 2
        const p = markerScreenPoint([gx, gy], { x: x0, y: y0 }, cameraRef.current, view)
        const shown =
          p.x >= -EDGE_PAD && p.x <= view.w + EDGE_PAD && p.y >= -EDGE_PAD && p.y <= view.h + EDGE_PAD
        el.style.display = shown ? '' : 'none'
        el.style.left = `${p.x}px`
        el.style.top = `${p.y}px`
      })
      frame = requestAnimationFrame(place)
    }
    frame = requestAnimationFrame(place)
    return () => cancelAnimationFrame(frame)
  }, [cameraRef])

  if (sats.length === 0) return null
  return (
    <>
      {sats.map((s, i) => {
        const key = `${s.company_id}-${s.kind}-${i}`
        const title = `${s.label} - ${s.company_name}: angle ${s.angle_deg}, height ${s.altitude_km} km, reach ${s.coverage}`
        return (
          <div
            key={key}
            ref={(el) => {
              if (el) boxes.current.set(key, el)
              else boxes.current.delete(key)
            }}
            className="satellite-marker"
            style={{ display: 'none' }}
            title={title}
            aria-label={title}
            data-satellite-kind={s.kind}
          >
            <span aria-hidden="true" className="satellite-marker-body" />
            <span aria-hidden="true" className="satellite-marker-wing satellite-marker-wing-l" />
            <span aria-hidden="true" className="satellite-marker-wing satellite-marker-wing-r" />
          </div>
        )
      })}
    </>
  )
}
