import { describe, expect, it } from 'vitest';
import { webMediaUrlForName, webMediaUrlFromPath } from './media';

describe('web media URLs', () => {
  it('builds the media endpoint for a generated name', () => {
    expect(webMediaUrlForName('0123456789abcdef0123456789abcdef.png')).toBe(
      '/api/data/media?name=0123456789abcdef0123456789abcdef.png'
    );
  });

  it('maps an absolute desktop path to the web media endpoint', () => {
    expect(webMediaUrlFromPath('/Users/me/data/media/0123456789abcdef0123456789abcdef.mp4')).toBe(
      '/api/data/media?name=0123456789abcdef0123456789abcdef.mp4'
    );
    expect(webMediaUrlFromPath('C:\\data\\media\\0123456789abcdef0123456789abcdef.png')).toBe(
      '/api/data/media?name=0123456789abcdef0123456789abcdef.png'
    );
  });

  it('leaves non-media URLs and unrecognised paths unchanged', () => {
    expect(webMediaUrlFromPath(null)).toBeNull();
    expect(webMediaUrlFromPath('data:image/png;base64,abc')).toBe('data:image/png;base64,abc');
    expect(webMediaUrlFromPath('https://example.com/wall.png')).toBe('https://example.com/wall.png');
    expect(webMediaUrlFromPath('/api/data/media?name=abc.png')).toBe('/api/data/media?name=abc.png');
    expect(webMediaUrlFromPath('/notes/photo.png')).toBe('/notes/photo.png');
  });
});
