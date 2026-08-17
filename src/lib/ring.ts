// Tampon circulaire pour l'historique des graphes temps réel.

export class RingBuffer {
  private t: Float64Array;
  private v: Float64Array;
  private head = 0;
  private len = 0;

  constructor(private capacity: number) {
    this.t = new Float64Array(capacity);
    this.v = new Float64Array(capacity);
  }

  push(time: number, value: number): void {
    this.t[this.head] = time;
    this.v[this.head] = value;
    this.head = (this.head + 1) % this.capacity;
    if (this.len < this.capacity) {
      this.len += 1;
    }
  }

  get length(): number {
    return this.len;
  }

  clear(): void {
    this.head = 0;
    this.len = 0;
  }

  /** Séries ordonnées du plus ancien au plus récent (format uPlot). */
  toArrays(): [number[], number[]] {
    const times: number[] = new Array(this.len);
    const values: number[] = new Array(this.len);
    const start = (this.head - this.len + this.capacity) % this.capacity;
    for (let i = 0; i < this.len; i++) {
      const idx = (start + i) % this.capacity;
      times[i] = this.t[idx];
      values[i] = this.v[idx];
    }
    return [times, values];
  }
}
