import { useEffect, useState } from 'react';
import { call } from '../bridge';
import { count } from '../format';
import { Modal } from './Modal';

interface Job {
  id: number;
  done: number;
  total: number;
  seconds: number;
}

/** Shown once an estimation has taken a moment, with how far it has come and a way to stop it. */
export function Progress({ name }: { name: string }) {
  const [job, setJob] = useState<Job | null>(null);
  const [stopping, setStopping] = useState(false);
  useEffect(() => {
    const t = setInterval(() => void call<Job[]>('progress').then((j) => setJob(j[0] ?? null), () => {}), 400);
    return () => clearInterval(t);
  }, []);
  if (!job || job.seconds < 0.5) return null;
  const stop = () => {
    setStopping(true);
    void call('cancel');
  };
  return (
    <Modal
      title={`Estimating ${name}`}
      onClose={stop}
      footer={
        <button type="button" className="btn" disabled={stopping} onClick={stop}>
          {stopping ? 'Stopping…' : 'Stop'}
        </button>
      }
    >
      <progress max={job.total || undefined} value={job.total ? job.done : undefined} aria-label="Progress" />
      <p className="muted">{job.total ? `${count(job.done)} of ${count(job.total)}` : 'Working'}</p>
    </Modal>
  );
}
