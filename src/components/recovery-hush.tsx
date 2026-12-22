import './recovery-hush.css'

export function RecoveryHush({ scene }: { scene: 'lost-signal' | 'lost-thread' }) {
  const path = `/assets/hush/${scene}`
  return <picture className="recovery-hush" aria-hidden="true">
    <source media="(prefers-reduced-motion: reduce)" srcSet={`${path}.png`} />
    <img width="160" height="96" src={`${path}.apng`} alt="" />
  </picture>
}
