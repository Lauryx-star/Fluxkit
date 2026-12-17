import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it, vi } from 'vitest';
import * as native from '../native';
import { selectOption } from '../test/selectOption';
import { CertificateSetting } from './CertificateSetting';

vi.mock('../native', () => ({
  getCertificatePolicy: vi.fn(),
  setCertificatePolicy: vi.fn(),
}));
const control = () => screen.getByRole('combobox', { name: 'Certificate checks' });

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(native.getCertificatePolicy).mockResolvedValue('verify');
  vi.mocked(native.setCertificatePolicy).mockResolvedValue();
});

it('shows the stored policy and saves a new choice', async () => {
  render(<CertificateSetting />);
  await waitFor(() => expect(control()).toHaveTextContent('Always verify certificates'));
  await selectOption(userEvent.setup(), control(), 'ignoreLocalhost');
  expect(native.setCertificatePolicy).toHaveBeenCalledWith('ignoreLocalhost');
  await waitFor(() =>
    expect(control()).toHaveTextContent('Ignore invalid certificates for localhost'),
  );
  expect(screen.getByText(/All other hosts are verified/)).toBeInTheDocument();
});

it('warns about the risk while certificates are ignored for every host', async () => {
  vi.mocked(native.getCertificatePolicy).mockResolvedValue('ignoreAll');
  render(<CertificateSetting />);
  expect(await screen.findByText(/Others on the network could read/)).toBeInTheDocument();
});

it('keeps the effective policy when saving fails', async () => {
  vi.mocked(native.setCertificatePolicy).mockRejectedValue('Synthetic write failure.');
  render(<CertificateSetting />);
  await waitFor(() => expect(control()).toBeEnabled());
  await selectOption(userEvent.setup(), control(), 'ignoreAll');
  expect(await screen.findByRole('alert')).toHaveTextContent('Synthetic write failure.');
  expect(control()).toHaveTextContent('Always verify certificates');
});

it('reports an unreadable policy and lets the user replace it', async () => {
  vi.mocked(native.getCertificatePolicy).mockRejectedValue('Synthetic read failure.');
  render(<CertificateSetting />);
  expect(await screen.findByRole('alert')).toHaveTextContent('Synthetic read failure.');
  await selectOption(userEvent.setup(), control(), 'verify');
  await waitFor(() => expect(screen.queryByRole('alert')).not.toBeInTheDocument());
  expect(control()).toHaveTextContent('Always verify certificates');
});
