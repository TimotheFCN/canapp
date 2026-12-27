import { useQuery } from '@tanstack/react-query'
import {
  AudioLines,
  Baby,
  Globe,
  KeyRound,
  Languages,
  Lock,
  LockOpen,
  LogOut,
  MonitorSmartphone,
  Pencil,
  Plus,
  SlidersHorizontal,
  Trash2,
  UsersRound,
} from 'lucide-react'
import { useState, type FormEvent } from 'react'
import { useNavigate } from 'react-router'
import { api, client, doorChanged, guarded, queries, type Device, type NewProfile } from '../api'
import logo from '../assets/tmdb.svg'
import { Group, Line, SwitchLine } from '../lines'
import { useMe, useSpeech } from '../me'
import { Avatar, Failed } from '../parts'
import { Menu, Sheet, Sure, useLeave } from '../sheet'
import { ConnectDevice, NewPassword, NewPin } from './door'
import { languageChoices, NameAndColour, saveProfile, soundChoices, useCountryChoices } from './profiles'

/** The server notes visits once an hour. */
const LATELY = 2 * 3600

type Doing = 'profile' | 'connect' | 'password' | 'pin' | 'new-pin' | 'remove-profile' | Device

export function Settings() {
  const t = useSpeech()
  const { account, profile, leave } = useMe()
  const go = useNavigate()
  const devices = useQuery(queries.devices())
  const countries = useCountryChoices()
  const [doing, setDoing] = useState<Doing>()
  const [choosing, setChoosing] = useState<{ what: 'language' | 'country' | 'sound'; from: HTMLElement }>()
  const [failed, setFailed] = useState(false)
  const close = () => {
    setDoing(undefined)
    void client.invalidateQueries({ queryKey: ['devices'] })
  }
  const shut = () => setChoosing(undefined)

  // Each choice is kept at once.
  const change = (c: Partial<NewProfile>) => {
    setFailed(false)
    saveProfile({ ...profile, ...c }, profile.id).catch(() => setFailed(true))
  }
  const another = () => {
    void go('/')
    leave()
  }
  const removeProfile = async () => {
    const answer = await guarded(() => api.DELETE('/api/profiles/{id}', { params: { path: { id: profile.id } } }))
    if (!answer) return
    if (!answer.response.ok) throw new Error(`${answer.response.status}`)
    another()
    await client.invalidateQueries({ queryKey: ['profiles'] })
  }
  const signOut = async (device: Device) => {
    const answer = await guarded(() => api.DELETE('/api/devices/{id}', { params: { path: { id: device.id } } }))
    if (!answer) return
    if (!answer.response.ok) throw new Error(`${answer.response.status}`)
    if (!device.here) return close()
    void go('/')
    await doorChanged()
  }
  const named = (of: { id: string; text: string }[], id: string) => of.find((o) => o.id === id)?.text ?? ''

  return (
    <div className="page settings">
      <h1>{t.settings}</h1>
      <div className="me">
        <Avatar profile={profile} />
        <div>
          <h2>{profile.name}</h2>
          {account.name !== profile.name && <p className="quiet">{t.accountOf(account.name)}</p>}
        </div>
        <button className="button" onClick={() => setDoing('profile')}>
          <Pencil />
          {t.change}
        </button>
        {account.kind === 'shared' && (
          <button className="button" onClick={another}>
            <UsersRound />
            {t.switchProfile}
          </button>
        )}
      </div>
      {failed && (
        <p role="alert" className="alert">
          {t.wrong}. {t.wrongHint}
        </p>
      )}
      {account.kind === 'admin' && (
        <Group>
          <Line icon={<SlidersHorizontal />} name={t.administration} to="/admin" />
        </Group>
      )}
      <Group title={t.preferences}>
        <Line
          icon={<Languages />}
          name={t.languageLabel}
          value={named(languageChoices(), profile.language)}
          act={(from) => setChoosing({ what: 'language', from })}
        />
        <Line
          icon={<Globe />}
          name={t.country}
          value={named(countries, profile.market)}
          act={(from) => setChoosing({ what: 'country', from })}
        />
        <Line
          icon={<AudioLines />}
          name={t.sound}
          value={profile.original ? t.original : t.dubbed}
          act={(from) => setChoosing({ what: 'sound', from })}
        />
        {account.kind === 'shared' && !profile.child && (
          <Line
            icon={<Lock />}
            name={t.pin}
            value={profile.pin ? t.on : t.off}
            act={() => setDoing(profile.pin ? 'pin' : 'new-pin')}
          />
        )}
        {account.kind !== 'admin' && (
          <SwitchLine
            icon={<Baby />}
            name={t.childProfile}
            on={!!profile.child}
            change={(child) => change({ child })}
          />
        )}
      </Group>
      {devices.isError ? (
        <Failed retry={() => void devices.refetch()} />
      ) : (
        <Group title={t.devices}>
          {devices.data?.map((d) => (
            <Line
              key={d.id}
              icon={<MonitorSmartphone />}
              name={d.name}
              more={
                d.here ? t.thisDevice : Date.now() / 1000 - d.seen < LATELY ? t.seenLately : t.lastSeen(t.ago(d.seen))
              }
              end={
                !d.here && (
                  <button
                    className="button plain"
                    onClick={() => setDoing(d)}
                    aria-label={`${t.signOutDevice} ${d.name}`}
                  >
                    {t.signOutDevice}
                  </button>
                )
              }
            />
          ))}
          <Line icon={<Plus />} name={t.connectDevice} act={() => setDoing('connect')} />
        </Group>
      )}
      <Group title={t.account}>
        <Line icon={<KeyRound />} name={t.changePassword} act={() => setDoing('password')} />
        <Line icon={<LogOut />} name={t.signOut} act={() => setDoing(devices.data?.find((d) => d.here))} />
      </Group>
      {account.kind === 'shared' && (
        <Group>
          <Line icon={<Trash2 />} name={t.removeProfile} danger act={() => setDoing('remove-profile')} />
        </Group>
      )}
      {/* Their terms ask for this logo and these words. */}
      <a className="credit" href="https://www.themoviedb.org" target="_blank" rel="noreferrer">
        <img src={logo} alt="TMDB" width="92" height="12" />
        <span lang="en">
          This product uses the TMDB API but is not endorsed or certified by TMDB. Streaming platforms by JustWatch.
        </span>
      </a>

      {choosing?.what === 'language' && (
        <Menu
          title={t.languageLabel}
          from={choosing.from}
          close={shut}
          of={languageChoices()}
          chosen={profile.language}
          choose={(language) => change({ language })}
        />
      )}
      {choosing?.what === 'country' && (
        <Menu
          title={t.country}
          from={choosing.from}
          close={shut}
          of={countries}
          chosen={profile.market}
          choose={(market) => change({ market })}
        />
      )}
      {choosing?.what === 'sound' && (
        <Menu
          title={t.sound}
          from={choosing.from}
          close={shut}
          of={soundChoices(t)}
          chosen={!!profile.original}
          choose={(original) => change({ original })}
        />
      )}
      {doing === 'profile' && (
        <Sheet title={t.editProfile} close={close}>
          <Look profile={profile} />
        </Sheet>
      )}
      {doing === 'connect' && <ConnectDevice close={close} />}
      {doing === 'pin' && (
        <Sheet title={t.pin} close={close}>
          <PinLines id={profile.id} change={() => setDoing('new-pin')} />
        </Sheet>
      )}
      {doing === 'new-pin' && <NewPin profile={profile} close={close} />}
      {doing === 'password' && (
        <NewPassword
          title={t.changePassword}
          close={close}
          save={(password) => api.PUT('/api/password', { body: { password } })}
        />
      )}
      {doing === 'remove-profile' && (
        <Sure title={t.removeProfile} hint={t.removeProfileSure} button={t.remove} yes={removeProfile} close={close} />
      )}
      {typeof doing === 'object' && (
        <Sure
          title={doing.here ? t.signOut : `${t.signOutDevice} ${doing.name}`}
          hint={t.signOutDeviceSure}
          button={doing.here ? t.signOut : t.signOutDevice}
          yes={() => signOut(doing)}
          close={close}
        />
      )}
    </div>
  )
}

function Look({ profile }: { profile: NewProfile & { id: number } }) {
  const t = useSpeech()
  const leave = useLeave()
  const [value, setValue] = useState({ name: profile.name, colour: profile.colour })
  const [state, setState] = useState<'ready' | 'saving' | 'failed'>('ready')
  const save = async (e: FormEvent) => {
    e.preventDefault()
    setState('saving')
    try {
      if (await saveProfile({ ...profile, ...value }, profile.id)) leave()
      setState('ready')
    } catch {
      setState('failed')
    }
  }
  return (
    <form className="form" onSubmit={(e) => void save(e)}>
      <NameAndColour value={value} change={(c) => setValue((old) => ({ ...old, ...c }))} />
      {state === 'failed' && (
        <p role="alert" className="alert">
          {t.wrong}. {t.wrongHint}
        </p>
      )}
      <div className="sheet-end">
        <button className="button main" disabled={state === 'saving'}>
          {t.save}
        </button>
      </div>
    </form>
  )
}

function PinLines({ id, change }: { id: number; change: () => void }) {
  const t = useSpeech()
  const leave = useLeave()
  const remove = async () => {
    const answer = await guarded(() => api.DELETE('/api/profiles/{id}/pin', { params: { path: { id } } })).catch(
      () => undefined,
    )
    if (!answer) return
    await client.invalidateQueries({ queryKey: ['profiles'] })
    leave()
  }
  return (
    <ul className="lines">
      <Line icon={<Lock />} name={t.changePin} act={change} />
      <Line icon={<LockOpen />} name={t.removePin} danger act={() => void remove()} />
    </ul>
  )
}
