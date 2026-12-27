import { useQuery } from '@tanstack/react-query'
import { Check, ChevronRight, KeyRound, Lock, LockOpen, LogOut, MonitorSmartphone, SlidersHorizontal, Trash2, UsersRound } from 'lucide-react'
import { AnimatePresence, motion } from 'motion/react'
import { useEffect, useState } from 'react'
import { Link, useNavigate } from 'react-router'
import logo from '../assets/tmdb.svg'
import { api, client, doorChanged, guarded, queries, type Device } from '../api'
import { useMe, useSpeech } from '../me'
import { Failed, Sure } from '../parts'
import { ConnectDevice, NewPassword, NewPin } from './door'
import { ProfileForm } from './profiles'

/** The server notes visits once an hour. */
const LATELY = 2 * 3600

export function Settings() {
  const t = useSpeech()
  const { account, profile, leave } = useMe()
  const go = useNavigate()
  const devices = useQuery(queries.devices())
  const [doing, setDoing] = useState<'connect' | 'password' | 'pin' | 'remove-profile' | Device>()
  const [saved, setSaved] = useState(false)
  useEffect(() => {
    if (!saved) return
    const wait = setTimeout(() => setSaved(false), 2500)
    return () => clearTimeout(wait)
  }, [saved])
  const close = () => {
    setDoing(undefined)
    void client.invalidateQueries({ queryKey: ['devices'] })
  }

  const change = () => {
    void go('/')
    leave()
  }
  const removeProfile = async () => {
    const answer = await guarded(() => api.DELETE('/api/profiles/{id}', { params: { path: { id: profile.id } } }))
    if (!answer) return
    if (!answer.response.ok) throw new Error(`${answer.response.status}`)
    change()
    await client.invalidateQueries({ queryKey: ['profiles'] })
  }
  const removePin = async () => {
    const answer = await guarded(() => api.DELETE('/api/profiles/{id}/pin', { params: { path: { id: profile.id } } })).catch(() => undefined)
    if (answer) await client.invalidateQueries({ queryKey: ['profiles'] })
  }
  const signOut = async (device: Device) => {
    const answer = await guarded(() => api.DELETE('/api/devices/{id}', { params: { path: { id: device.id } } }))
    if (!answer) return
    if (!answer.response.ok) throw new Error(`${answer.response.status}`)
    if (!device.here) return close()
    void go('/')
    await doorChanged()
  }

  return (
    <div className="page settings">
      <div className="page-top">
        <h1>{t.settings}</h1>
        {account.kind === 'shared' && <button className="button" onClick={change}><UsersRound />{t.switchProfile}</button>}
      </div>
      {account.kind === 'admin' && (
        <Link to="/admin" viewTransition className="way-in">
          <SlidersHorizontal aria-hidden="true" />
          <span><strong>{t.administration}</strong><span className="quiet">{t.administrationHint}</span></span>
          <ChevronRight aria-hidden="true" />
        </Link>
      )}
      <section>
        <h2>{t.editProfile}</h2>
        <ProfileForm
          key={profile.id}
          account={account}
          profile={profile}
          done={() => setSaved(true)}
          button={
            <AnimatePresence mode="popLayout" initial={false}>
              <motion.span key={String(saved)} className="swap" initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -8 }}>
                {saved ? <Check /> : t.save}
              </motion.span>
            </AnimatePresence>
          }
          more={account.kind === 'shared' && <button type="button" className="button plain danger" onClick={() => setDoing('remove-profile')}><Trash2 />{t.removeProfile}</button>}
        />
      </section>
      {account.kind === 'shared' && !profile.child && (
        <section>
          <h2>{t.pin}</h2>
          <div className="actions-line">
            <button className="button" onClick={() => setDoing('pin')}><Lock />{profile.pin ? t.changePin : t.addPin}</button>
            {profile.pin && <button className="button" onClick={() => void removePin()}><LockOpen />{t.removePin}</button>}
          </div>
        </section>
      )}
      <section>
        <h2>{t.devices}</h2>
        {devices.isError && <Failed retry={() => void devices.refetch()} />}
        <ul className="sources">
          {devices.data?.map((d) => (
            <li key={d.id}>
              <div>
                <h3>{d.name}</h3>
                <p className="quiet">{d.here ? t.thisDevice : Date.now() / 1000 - d.seen < LATELY ? t.seenLately : t.lastSeen(t.ago(d.seen))}</p>
              </div>
              {!d.here && <button className="button plain" onClick={() => setDoing(d)} aria-label={`${t.signOutDevice} ${d.name}`}><LogOut />{t.signOutDevice}</button>}
            </li>
          ))}
        </ul>
        <button className="button" onClick={() => setDoing('connect')}><MonitorSmartphone />{t.connectDevice}</button>
      </section>
      <section>
        <h2>{t.account}</h2>
        <p className="quiet">{t.accountOf(account.name)}</p>
        <div className="actions-line">
          <button className="button" onClick={() => setDoing('password')}><KeyRound />{t.changePassword}</button>
          <button className="button" onClick={() => setDoing(devices.data?.find((d) => d.here))}><LogOut />{t.signOut}</button>
        </div>
      </section>
      {/* Their terms ask for this logo and these words. */}
      <a className="credit" href="https://www.themoviedb.org" target="_blank" rel="noreferrer">
        <img src={logo} alt="TMDB" width="92" height="12" />
        <span lang="en">This product uses the TMDB API but is not endorsed or certified by TMDB. Streaming platforms by JustWatch.</span>
      </a>
      {doing === 'connect' && <ConnectDevice close={close} />}
      {doing === 'pin' && <NewPin profile={profile} close={close} />}
      {doing === 'password' && <NewPassword title={t.changePassword} close={close} save={(password) => api.PUT('/api/password', { body: { password } })} />}
      {doing === 'remove-profile' && <Sure title={t.removeProfile} hint={t.removeProfileSure} button={t.remove} yes={removeProfile} close={close} />}
      {typeof doing === 'object' && <Sure title={doing.here ? t.signOut : `${t.signOutDevice} ${doing.name}`} hint={t.signOutDeviceSure} button={doing.here ? t.signOut : t.signOutDevice} yes={() => signOut(doing)} close={close} />}
    </div>
  )
}
