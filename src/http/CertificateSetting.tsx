import { useEffect, useId, useState } from 'react';
import * as native from '../native';
import { Select } from '../ui/Select';
import type { CertificatePolicy } from './types';

const hints: Record<CertificatePolicy, string> = {
  verify: 'Requests to servers with invalid or self-signed certificates fail.',
  ignoreLocalhost:
    'Accepts any certificate from localhost, *.localhost, 127.x.x.x and ::1. All other hosts are verified.',
  ignoreAll:
    'Accepts any certificate from every host. Others on the network could read or change requests, including credentials.',
};

/** Personal setting for API and token requests; native code stores and enforces it. */
export function CertificateSetting() {
  const id = useId();
  const [policy, setPolicy] = useState<CertificatePolicy | null>(null);
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState('');
  useEffect(() => {
    let active = true;
    native
      .getCertificatePolicy()
      .then(
        (loaded) => active && setPolicy(loaded),
        (reason: unknown) =>
          active &&
          setError(
            typeof reason === 'string' ? reason : 'The certificate setting could not be read.',
          ),
      )
      .finally(() => active && setBusy(false));
    return () => {
      active = false;
    };
  }, []);
  async function change(next: CertificatePolicy) {
    setBusy(true);
    setError('');
    try {
      await native.setCertificatePolicy(next);
      setPolicy(next);
    } catch (reason) {
      setError(typeof reason === 'string' ? reason : 'The certificate setting could not be saved.');
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="settings-field">
      <span id={`${id}-label`}>Certificate checks</span>
      <Select
        aria-labelledby={`${id}-label`}
        aria-describedby={`${id}-hint`}
        value={policy ?? ''}
        disabled={busy}
        onValueChange={(value) => void change(value as CertificatePolicy)}
      >
        {!policy && (
          <option value="" disabled>
            {busy ? 'Loading…' : 'Choose a setting'}
          </option>
        )}
        <option value="verify">Always verify certificates</option>
        <option value="ignoreLocalhost">Ignore invalid certificates for localhost</option>
        <option value="ignoreAll">Ignore invalid certificates for all hosts</option>
      </Select>
      <span
        id={`${id}-hint`}
        className={policy === 'ignoreAll' ? 'settings-row-warning' : 'settings-row-hint'}
      >
        {policy && hints[policy]}
      </span>
      {error && <p role="alert">{error}</p>}
    </div>
  );
}
