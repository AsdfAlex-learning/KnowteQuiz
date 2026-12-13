import { mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import TitleBar from './TitleBar.vue';
import { useLayoutStore } from '@/stores/layout';

const tauri = vi.hoisted(() => ({ isTauri: vi.fn(() => false) }));

vi.mock('@/services/tauri', () => tauri);
vi.mock('@/services/settings', async () => {
  const { settingsServiceMock } = await import('@/test/mocks');
  return settingsServiceMock();
});

describe('TitleBar', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    tauri.isTauri.mockReturnValue(false);
    vi.clearAllMocks();
  });

  function mountBar() {
    return mount(TitleBar, { global: { plugins: [createPinia()] } });
  }

  it('shows the app identity instead of window controls in web mode', () => {
    const wrapper = mountBar();

    expect(wrapper.text()).toContain('KnowteQuiz');
    expect(wrapper.findAll('.traffic-light')).toHaveLength(0);
  });

  it('renders the window controls in Tauri mode', () => {
    tauri.isTauri.mockReturnValue(true);
    const wrapper = mountBar();

    expect(wrapper.findAll('.traffic-light')).toHaveLength(3);
  });

  it('toggles the side panels and reports the pressed state', async () => {
    const wrapper = mountBar();
    const layoutStore = useLayoutStore();
    const [left, right] = wrapper.findAll('button.btn--icon');

    expect(left.attributes('aria-pressed')).toBe('true');
    await left.trigger('click');
    expect(layoutStore.leftPanelOpen).toBe(false);
    expect(left.attributes('aria-pressed')).toBe('false');

    await right.trigger('click');
    expect(layoutStore.rightPanelOpen).toBe(false);
  });

  it('emits openSettings from the settings button', async () => {
    const wrapper = mountBar();

    await wrapper.get('[data-testid="open-settings"]').trigger('click');

    expect(wrapper.emitted('openSettings')).toHaveLength(1);
  });

  it('renders the center slot', () => {
    const wrapper = mount(TitleBar, {
      global: { plugins: [createPinia()] },
      slots: { center: 'Ownership' },
    });

    expect(wrapper.text()).toContain('Ownership');
  });
});
