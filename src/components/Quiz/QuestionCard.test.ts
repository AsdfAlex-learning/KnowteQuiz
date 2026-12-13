import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import QuestionCard from './QuestionCard.vue';
import OptionCard from './OptionCard.vue';
import { makeQuestion } from '@/test/fixtures';
import { activeLocale } from '@/utils/locale';

describe('QuestionCard', () => {
  it('highlights the correct option when the model answer is option text', () => {
    const wrapper = mount(QuestionCard, {
      props: {
        question: makeQuestion({ answer: 'Alpha' }),
        currentIndex: 0,
        total: 1,
        selectedOptions: [],
        submitted: true,
      },
    });

    const options = wrapper.findAllComponents(OptionCard);

    expect(options[0].props('state')).toBe('correct');
    expect(options[1].props('state')).toBe('default');
  });

  it('removes repeated option labels from rendered option text', () => {
    const wrapper = mount(QuestionCard, {
      props: {
        question: makeQuestion({ options: ['A. Alpha', 'B\uff1aBeta'] }),
        currentIndex: 0,
        total: 1,
        selectedOptions: [],
        submitted: false,
      },
    });

    const options = wrapper.findAllComponents(OptionCard);

    expect(options[0].props('text')).toBe('Alpha');
    expect(options[1].props('text')).toBe('Beta');
  });
});

describe('QuestionCard markdown rendering', () => {
  it('renders question markdown and keeps raw html inert', () => {
    const wrapper = mount(QuestionCard, {
      props: {
        question: makeQuestion({
          id: 'q2',
          question_type: 'short',
          question: '**Important** concept <img src=x>',
          options: [],
          answer: 'Answer',
        }),
        currentIndex: 0,
        total: 1,
        selectedOptions: [],
        submitted: false,
      },
    });

    const heading = wrapper.find('h2');
    expect(heading.html()).toContain('<strong>Important</strong>');
    expect(heading.html()).toContain('&lt;img');
    expect(heading.find('img').exists()).toBe(false);
  });
});

describe('QuestionCard type badge', () => {
  it('shows the translated question type instead of the raw enum value', () => {
    const previous = activeLocale.value;
    activeLocale.value = 'zh-CN';

    const wrapper = mount(QuestionCard, {
      props: {
        question: makeQuestion({ question_type: 'multiple' }),
        currentIndex: 0,
        total: 1,
        selectedOptions: [],
        submitted: false,
      },
    });

    expect(wrapper.text()).toContain('多选');
    expect(wrapper.text()).not.toContain('multiple');

    activeLocale.value = previous;
  });
});
