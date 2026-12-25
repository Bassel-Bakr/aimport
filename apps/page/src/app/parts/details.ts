// What a copy says about itself: its description, its kind and its tags.

import { Component, computed, inject, signal } from '@angular/core';

import type { Change } from '../core/data';
import { describe, has, split, suggest } from '../core/describing';
import { knobs } from '../core/scoring';
import { Builder } from '../state/builder';
import { Likes } from '../state/likes';
import { isWeb } from '../state/link';
import { Notice } from '../state/notice';
import { Session } from '../state/session';

/** Changes what a copy says about itself. */
@Component({
  selector: 'app-details',
  templateUrl: './details.html',
  host: { class: 'card flex flex-col gap-3 p-3' },
})
export class Details {
  /** The copy. */
  protected readonly builder = inject(Builder);
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** What finds similar scenarios. */
  protected readonly likes = inject(Likes);
  /** What says how it goes. */
  private readonly notice = inject(Notice);
  /** Whether the page has no program, so it knows no other scenarios. */
  protected readonly isWeb = isWeb;
  /** What the file has. */
  protected readonly about = computed(() => this.builder.sheet()?.about ?? null);
  /** The description of a copy whose file has none. */
  private readonly own = signal('');
  /** Whether the description is being written. */
  protected readonly isWriting = signal(false);
  /** Whether somebody wants tags of similar scenarios. */
  protected readonly wantsTags = signal(false);
  /** The description. */
  protected readonly text = computed(() => {
    const names = this.about()?.text;
    if (!names) return this.own();
    const [key, line] = names;
    return (this.valueOf(key) ?? '').replaceAll(line, '\n');
  });
  /** What somebody can choose. A value that is not among the usual ones comes first. */
  protected readonly picks = computed(() => {
    const { picks = [], can_add: canAdd = false } = this.about() ?? {};
    const all = picks.map((pick, index) => {
      const value = this.valueOf(pick.key);
      const usual = this.optionsOf(index, index ? this.valueOf(picks[index - 1].key) : null);
      const options = value === null || usual.includes(value) ? usual : [value, ...usual];
      const isScale = options.length > 0 && options.every((it) => it.length === 1);
      return { ...pick, index, value, options, isScale };
    });
    return all.filter(({ value }) => canAdd || value !== null);
  });
  /** The tags for a search. */
  protected readonly tags = computed(() => {
    const key = this.about()?.tags;
    return key ? split(this.valueOf(key) ?? '') : [];
  });
  /** Tags that similar scenarios have. */
  protected readonly suggested = computed(() =>
    this.wantsTags() ? suggest(this.tags(), this.likes.matches() ?? []) : [],
  );

  /** Returns the value of a setting, if the file has it. */
  private valueOf(wanted: string): string | null {
    const { groups = [], about } = this.builder.sheet() ?? {};
    const fields = groups.find(({ id }) => id === about?.group)?.fields ?? [];
    return fields.find(({ key }) => key.toLowerCase() === wanted.toLowerCase())?.value ?? null;
  }

  /** Returns the usual values of a choice, which can depend on the one before it. */
  private optionsOf(index: number, before: string | null): string[] {
    const sets = this.about()?.picks[index]?.options ?? [];
    return sets.find(([when]) => !when || when === before)?.[1] ?? [];
  }

  /** Returns the change of a setting. */
  private set(key: string, value: string): Change {
    return { do: 'set', group: this.about()?.group ?? '', key, value };
  }

  /** Changes the description. */
  protected write(text: string): void {
    const names = this.about()?.text;
    if (text === this.text()) return;
    if (!names) {
      this.own.set(text);
      return;
    }
    const [key, line] = names;
    const lines = text.trimEnd().split(/\r?\n/);
    const value = lines.map((it) => it.replaceAll(/\p{Cc}/gu, ' ')).join(line);
    this.builder.add(this.set(key, value));
  }

  /** Writes the description from the scenario. */
  protected async compose(): Promise<void> {
    this.isWriting.set(true);
    const traits = await this.likes.look();
    const scene = this.session.pair()?.scenes[0];
    const sheet = this.builder.sheet();
    if (scene && sheet) this.write(describe(scene, traits ?? null, knobs(sheet)));
    this.isWriting.set(false);
  }

  /** Copies the description. */
  protected async copy(): Promise<void> {
    try {
      await navigator.clipboard.writeText(this.text());
      this.notice.say('The description is copied.');
    } catch {
      this.notice.complain('The browser does not allow that. Mark the text and copy it yourself.');
    }
  }

  /** Chooses a value, and another one for the next choice if that does not fit any more. */
  protected choose(index: number, value: string): void {
    const picks = this.about()?.picks ?? [];
    const changes = [this.set(picks[index].key, value)];
    const next = picks[index + 1];
    const depends = next?.options.some(([when]) => when);
    const options = this.optionsOf(index + 1, value);
    const last = options.at(-1);
    if (depends && last && !options.includes(this.valueOf(next.key) ?? '')) {
      changes.push(this.set(next.key, last));
    }
    this.builder.join(changes);
  }

  /** Changes the tags. */
  private setTags(tags: string[]): void {
    const key = this.about()?.tags;
    if (key) this.builder.add(this.set(key, tags.join(', ')));
  }

  /** Adds tags, with commas between them. */
  protected add(text: string): void {
    const fresh = split(text).filter((tag) => !has(this.tags(), tag));
    if (fresh.length) this.setTags([...this.tags(), ...fresh]);
  }

  /** Takes a tag away. */
  protected remove(index: number): void {
    this.setTags(this.tags().filter((_, i) => i !== index));
  }

  /** Looks for tags of similar scenarios. */
  protected async find(): Promise<void> {
    this.wantsTags.set(true);
    await Promise.all([this.likes.load(), this.likes.look()]);
  }
}
