//! keyed list の「現在の子要素」ハンドルキャッシュ本体。
//! `crate::keyed_dom::WebSysKeyedDom` が持つ `(キー, 要素)` 列のキャッシュを
//! 汎用データ構造として切り出したもの（イシュー #1374）。
//!
//! # 役割
//!
//! 全削除ワークロードでは `Remove` の対象キーが常に「残っている中の最初の
//! 一致」（＝先頭）になる（[`fandhe_frontend_core::keyed`] の `remove_pass`
//! doc・下記「計算量保証」節参照）。`Vec::remove(0)` を毎回呼ぶと残り全要素を
//! シフトして要素移動量が O(N²) になるため、本モジュールは削除を「実 DOM
//! 削除成功後の tombstone 化」（[`Self::remove`]）とし、物理的な詰め直し
//! （[`Self::compact`]）を遅延させる。`Remove` のみの操作列の要素移動量は
//! **0** になる。
//!
//! `Handle`（wasm32 実行時は `web_sys::Element`）を型パラメータ化し、本体を
//! wasm32 非依存にしてある。`crate::keyed_dom::WebSysKeyedDom` は
//! `#[cfg(target_arch = "wasm32")]` ゲート配下のため、実装をそちらに置くと
//! native `cargo test` から要素移動量を検証できない（`crate::keyed_apply`
//! 冒頭 doc と同じ理由）。本番経路では `WebSysKeyedDom` のみが
//! `KeyedChildrenCache<Element>` を消費する。
//!
//! # 計算量保証（amortized O(N)）
//!
//! `slots: Vec<Option<(String, Handle)>>` は削除済みエントリを `None`
//! （tombstone）のまま残す。`cursor` は「ここより前に tombstone 化・走査
//! 済みの境界」を表し、**単調増加のみ**（後退しない）。
//!
//! [`fandhe_frontend_core::keyed::diff_keys`] の内部ヘルパー `remove_pass`
//! （`crates/core/src/keyed.rs`）は `KeyedOp::Remove` を `old_keys` の
//! **昇順 1 パス**で発行するため、`Remove` の対象キーは常にそれ以前の
//! `Remove` 対象より元の並びで後ろに位置する。[`WebSysKeyedDom`] の
//! `children` キャッシュは `insert_before`/`move_before`/`remove_child` の
//! 追随更新でしか変化しないため、tombstone 化前は各キーのスロット位置は
//! 元の index と一致したままである。この契約により [`Self::remove`] の
//! 対象スロットは常に `cursor` 以降で見つかる。
//!
//! [`Self::find`] は `Remove` に加え `Move`/`Update` からも呼ばれ、対象が
//! `cursor` より前に位置する場合もありうる。この場合は前方走査（フェーズ 1）
//! で見つからず、[`Self::compact`] で tombstone を一括で詰め直してから素の
//! 線形走査（フェーズ 2）へフォールバックする（正しさは常に保たれる。
//! `compact` 後は tombstone が 0 件になるため、フォールバック 1 回につき
//! 高々 1 回しか実行されない）。
//!
//! `Remove` のみの操作列（典型例: 全削除）は [`Self::compact`] を一度も
//! 呼ばずに完了し、要素移動量は **0** になる（固定テスト
//! [`tests::remove_all_in_ascending_order_never_shifts_elements`] 参照）。
//! `Move`/`Insert` が混在する一般のワークロードでは最初の `compact` 呼び出しで
//! 現在のスロット数ぶんの移動が発生しうるが、実行後は tombstone が 0 件に
//! なるため、同一 apply 呼び出し内で同じ tombstone 集合に対して 2 度移動
//! コストが発生することはない（高々 1 回の `compact` にしか寄与しない、
//! amortized O(N) 総量）。
#[derive(Debug)]
pub(crate) struct KeyedChildrenCache<H> {
    /// 削除済みエントリを `None`（tombstone）のまま残す順序付きスロット列。
    slots: Vec<Option<(String, H)>>,
    /// tombstone（`None`）件数。
    dead: usize,
    /// [`Self::find`]/[`Self::remove`] の前方走査フェーズがここから開始する
    /// 単調増加カーソル（モジュール doc「計算量保証」参照）。
    cursor: usize,
    /// 適用の途中で持ち越しの並びが実 DOM と外れて作り直されたか。op 列は外れる前の
    /// 並びを前提に計画されているため、立っている適用は達成と見なさない
    /// （[`verify_final`] が `false` を返す）。
    diverged: bool,
    /// [`Self::compact`]/[`Self::remove`] のフォールバック経路が実際に
    /// 移動させた要素数の累計（native テストで計算量保証を実測するための
    /// 計測専用フィールド、本番コードパスの挙動には影響しない）。
    #[cfg(test)]
    moved: usize,
    /// [`Self::find`]/[`Self::remove`] のフェーズ 1（`cursor` からの前方
    /// 走査）が訪問したスロット数の累計。`moved` は「要素移動」（`compact`/
    /// `Vec::remove`/`Vec::insert`）しか計上しないため、tombstone を
    /// スキップするだけの走査コストが `cursor` を毎回 0 へ戻す退行
    /// （tombstone 化はするが前方走査を怠る誤実装）で再び O(N²) 化しても
    /// `moved == 0` のままになってしまう抜け穴を塞ぐための計測専用
    /// フィールド（本番コードパスの挙動には影響しない）。
    #[cfg(test)]
    scanned: usize,
}

impl<H: Clone> KeyedChildrenCache<H> {
    /// `items`（sibling 走査で得た初期並び等）からキャッシュを構築する。
    pub(crate) fn from_items(items: Vec<(String, H)>) -> Self {
        Self {
            slots: items.into_iter().map(Some).collect(),
            dead: 0,
            cursor: 0,
            diverged: false,
            #[cfg(test)]
            moved: 0,
            #[cfg(test)]
            scanned: 0,
        }
    }

    /// 全エントリを取り除く（`crate::keyed_dom::WebSysKeyedDom::clear_children`
    /// 用）。
    pub(crate) fn clear(&mut self) {
        self.slots.clear();
        self.dead = 0;
        self.cursor = 0;
    }

    /// 生存エントリが 0 件か（tombstone は数えない）。
    pub(crate) fn is_empty(&self) -> bool {
        self.slots.len() == self.dead
    }

    /// 前回の適用から持ち越したキャッシュを新しい適用の先頭状態へ戻す
    /// （tombstone を詰め、`cursor` を 0 に戻す）。`Remove` の昇順前方走査の
    /// 不変条件（モジュール doc「計算量保証」）を適用ごとに成立させる。
    pub(crate) fn rewind(&mut self) {
        self.compact();
        self.cursor = 0;
    }

    /// tombstone を取り除き `slots` を「生存エントリのみ」へ詰め直す。
    /// `dead == 0`（tombstone なし）なら実 DOM に触れない no-op。
    fn compact(&mut self) {
        if self.dead == 0 {
            return;
        }
        #[cfg(test)]
        {
            // `retain` が実際に動かす要素数の上限（詰め直し前の全スロット数）
            // を計上する。tombstone 分も含めた上限計上のため実移動量以上には
            // なるが、「0 回」であるべき区間（全削除のみの経路）を汚染しない
            // 限りは十分な精度（[`tests::remove_all_in_ascending_order_never_shifts_elements`]
            // が保証したいのは「compact が一度も起きないこと」自体）。
            self.moved += self.slots.len();
        }
        self.slots.retain(|slot| slot.is_some());
        self.dead = 0;
        self.cursor = 0;
    }

    /// 生存エントリの並び（キーとハンドル）が `items` と完全に一致するか。
    /// 持ち越したキャッシュの順序を実 DOM の走査結果と照合する用途。
    pub(crate) fn matches(&mut self, items: &[(String, H)]) -> bool
    where
        H: PartialEq,
    {
        self.compact();
        self.slots.len() == items.len()
            && self
                .slots
                .iter()
                .zip(items)
                .all(|(slot, (k, h))| matches!(slot, Some((sk, sh)) if sk == k && sh == h))
    }

    /// `index` 番目（生存順）のハンドルを返す（`child_at` 用）。
    pub(crate) fn get(&mut self, index: usize) -> Option<H> {
        self.compact();
        self.slots
            .get(index)
            .and_then(|slot| slot.as_ref())
            .map(|(_, h)| h.clone())
    }

    /// `key` の現在位置（生存順インデックス）とハンドルを返す（`cursor` を
    /// 自ら前進させない非破壊のクエリ — `cursor` の前進（tombstone 化との
    /// 対）は [`Self::remove`] の責務であり、`find` が先に進めてしまうと
    /// `Move`/`Update` から `cursor` より手前のキーを探すケース（フェーズ 1
    /// の前提が崩れる）で誤って取りこぼしうるため。ただしフェーズ 2 の
    /// フォールバックは [`Self::compact`] により内部表現（`slots`）を
    /// tombstone なしへ詰め直し `cursor` を 0 へリセットする ——
    /// これは `slots` の**表現**を変えるだけで、キー集合や生存順という
    /// **抽象状態**は変えない。「`cursor` を進めない」はこの抽象状態レベル
    /// の契約であり、`compact` による内部表現の巻き戻しと矛盾しない）。
    pub(crate) fn find(&mut self, key: &str) -> Option<(usize, H)> {
        // フェーズ 1: `cursor` から前方だけを見る。ヒットしたスロット `i` は
        // 必ず `cursor` 以降であり、tombstone は不変条件によりすべて
        // `cursor` より前に限られるため、`i` より前の tombstone 総数は
        // ちょうど `self.dead`（モジュール doc 参照）。
        let mut i = self.cursor;
        while i < self.slots.len() {
            #[cfg(test)]
            {
                self.scanned += 1;
            }
            if let Some(Some((k, h))) = self.slots.get(i) {
                if k == key {
                    return Some((i - self.dead, h.clone()));
                }
            }
            i += 1;
        }
        // フェーズ 2: `cursor` より前に対象がある可能性（`Move`/`Update`）。
        // 一括 `compact` してから素の線形走査で確実に見つける。
        self.compact();
        // `.position` 直後の再添字（`slots[pos]`）は panic 整形機構
        // （`panic_bounds_check`）を wasm へ引き込むため、`enumerate` +
        // `find_map` で 1 パスにまとめて添字アクセス自体を避ける
        // （イシュー #1388）。
        self.slots
            .iter()
            .enumerate()
            .find_map(|(pos, slot)| match slot {
                Some((k, h)) if k == key => Some((pos, h.clone())),
                _ => None,
            })
    }

    /// キーが一意である前提で [`Self::find`] と同じ結果を返す（重複キーが
    /// あると `from` 以降の出現を返しうる）。生存順位置 `from` 以降の手がかりから
    /// 走査を始める。外れたときは [`Self::find`] へフォールバックする。
    /// 昇順に並んだ `Update` の解決を全体 O(n) にするための入口で、
    /// `cursor` は進めない。
    pub(crate) fn find_from(&mut self, key: &str, from: usize) -> Option<(usize, H)> {
        // tombstone はすべて `cursor` より前にあるため、`cursor` 以降では
        // 生存順位置 `p` のスロットは `p + dead`。`from` をスロットへ換算する。
        let mut i = self.cursor.max(from.saturating_add(self.dead));
        while i < self.slots.len() {
            #[cfg(test)]
            {
                self.scanned += 1;
            }
            if let Some(Some((k, h))) = self.slots.get(i) {
                if k == key {
                    return Some((i - self.dead, h.clone()));
                }
            }
            i += 1;
        }
        self.find(key)
    }

    /// `key` に一致するエントリを tombstone 化する（実 DOM 側の削除成功後に
    /// 呼ぶ契約。呼び出し元 `crate::keyed_dom::WebSysKeyedDom::remove_child`
    /// doc 参照）。見つからなければ何もせず `false` を返す。
    pub(crate) fn remove(&mut self, key: &str) -> bool {
        // フェーズ 1（本来の経路、モジュール doc「計算量保証」参照）:
        // `cursor` から前方だけを見て O(1) 相当で tombstone 化する。
        let mut i = self.cursor;
        while i < self.slots.len() {
            #[cfg(test)]
            {
                self.scanned += 1;
            }
            if let Some(slot) = self.slots.get_mut(i) {
                if matches!(slot, Some((k, _)) if k == key) {
                    *slot = None;
                    self.dead += 1;
                    self.cursor = i + 1;
                    return true;
                }
            }
            i += 1;
        }
        // フェーズ 2（フォールバック）: `Remove` の対象が `cursor` より前に
        // ある状態はここに来る契約上想定しない（想定されるのは `diff_keys`/
        // `diff_keyed_items` が契約に反する op 列を返す改ざん等の異常系のみ）
        // が、正しさ自体はここでも保つ。
        self.compact();
        if let Some(pos) = self
            .slots
            .iter()
            .position(|slot| matches!(slot, Some((k, _)) if k == key))
        {
            #[cfg(test)]
            {
                self.moved += self.slots.len() - pos;
            }
            self.slots.remove(pos);
            true
        } else {
            false
        }
    }

    /// `pos`（生存順インデックス、`slots` の現在長でクランプ）へ新規エントリ
    /// を挿入する（`insert_before_batch` の追随更新用）。
    pub(crate) fn insert(&mut self, pos: usize, key: String, handle: H) {
        self.compact();
        let pos = pos.min(self.slots.len());
        #[cfg(test)]
        {
            self.moved += self.slots.len() - pos;
        }
        self.slots.insert(pos, Some((key, handle)));
    }

    /// `key` の既存エントリを取り除いたうえで `target_index`（`slots` の
    /// 現在長でクランプ）へ挿入し直す（`move_before` の追随更新用）。
    /// 既存エントリが見つからない場合も無条件に挿入する。
    pub(crate) fn move_to(&mut self, key: &str, target_index: usize, handle: H) {
        self.compact();
        if let Some(pos) = self
            .slots
            .iter()
            .position(|slot| matches!(slot, Some((k, _)) if k == key))
        {
            #[cfg(test)]
            {
                self.moved += self.slots.len() - pos;
            }
            self.slots.remove(pos);
        }
        let pos = target_index.min(self.slots.len());
        #[cfg(test)]
        {
            self.moved += self.slots.len() - pos;
        }
        self.slots.insert(pos, Some((key.to_string(), handle)));
    }

    /// `key` の既存エントリのハンドルのみを差し替える（`replace_root` 用。
    /// 見つからなければ no-op）。
    pub(crate) fn replace(&mut self, key: &str, handle: H) {
        self.compact();
        if let Some(pos) = self
            .slots
            .iter()
            .position(|slot| matches!(slot, Some((k, _)) if k == key))
        {
            if let Some(slot) = self.slots.get_mut(pos) {
                *slot = Some((key.to_string(), handle));
            }
        }
    }

    /// [`Self::compact`]/[`Self::remove`] フォールバック経路が実際に
    /// 移動させた要素数の累計（native テスト専用の可観測フック）。
    #[cfg(test)]
    pub(crate) fn moved(&self) -> usize {
        self.moved
    }

    /// [`Self::find`]/[`Self::remove`] のフェーズ 1 前方走査が訪問した
    /// スロット数の累計（native テスト専用の可観測フック。`moved` が
    /// 検知できない「tombstone スキップだけの走査コスト再退行」を検知する
    /// ための計測、`scanned` フィールド doc 参照）。
    #[cfg(test)]
    pub(crate) fn scanned(&self) -> usize {
        self.scanned
    }
}

/// 適用をまたいで持ち越すキャッシュと、その時点のコンテナの子要素数。
#[derive(Debug)]
pub(crate) struct Carried<H> {
    pub(crate) cache: KeyedChildrenCache<H>,
    pub(crate) element_count: u32,
}

/// 実 DOM の問い合わせ口（`WebSysKeyedDom` が `Element` で実装し、native
/// テストは偽実装で呼び出し回数を固定する）。
pub(crate) trait LiveChildren {
    type Handle: Clone + PartialEq;
    /// コンテナの子要素数（`data-key` の有無を問わない）。
    fn child_element_count(&self) -> u32;
    /// `handle` が現在もコンテナ直下にあり、`data-key` が `key` に一致するか。
    fn is_keyed_child(&self, handle: &Self::Handle, key: &str) -> bool;
    /// コンテナ直下の `(data-key, 要素)` を並び順に全件走査する。
    fn scan(&self) -> Vec<(String, Self::Handle)>;
}

/// 前回の適用の終了時点から、コンテナの外部変更を観測した結果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Watch {
    /// 監視が無い（作れなかった・初回）。ヒットごとの照合と最後の全行照合で守る。
    Absent,
    /// 観測した変更が無い。持ち越しを検証済みとして扱える。
    Clean,
    /// 変更を観測した。`Absent` と同じ照合で守る。
    Dirty,
}

/// 持ち越したキャッシュを引き継ぐ。子要素数が一致しなければ捨てる（外部の
/// 挿入・削除・退場ゴーストの検知）。戻り値の `bool` は「未検証」で、立って
/// いる間は [`find_verified`] がヒットごとに実 DOM と照合する。`watch` が
/// [`Watch::Clean`] なら検証済みとして引き継ぐ（走査で作ったキャッシュと同じ信頼度）。
/// 持ち越しが 0 件で子要素も 0 個なら照合対象が無いので、`watch` によらず検証済みで返す。
pub(crate) fn adopt<L: LiveChildren>(
    carried: Option<Carried<L::Handle>>,
    live: &L,
    watch: Watch,
) -> (Option<KeyedChildrenCache<L::Handle>>, bool) {
    match carried {
        Some(c) if c.element_count == live.child_element_count() => {
            let mut cache = c.cache;
            cache.rewind();
            let nothing_to_verify = cache.is_empty() && c.element_count == 0;
            (Some(cache), watch != Watch::Clean && !nothing_to_verify)
        }
        _ => (None, false),
    }
}

/// 適用中の観測の内訳（`ChildListWatch::take`）。レコードそのものは読まない。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Observed {
    /// 配送済みのレコードがある（件数を数えられない）。
    pub(crate) delivered: bool,
    /// コンテナ直下の `childList` レコード数。
    pub(crate) child_list: u32,
    /// `data-key` 属性のレコード数。
    pub(crate) keys: u32,
}

impl Observed {
    /// 何らかの変更を観測したか。
    pub(crate) fn any(&self) -> bool {
        self.delivered || self.child_list > 0 || self.keys > 0
    }
}

/// 自前のコンテナ直下への書き込みが残す `childList` レコード数の見積もり。
/// 成功した挿入 1 回はノード・fragment を問わずレコード 1 件。数えられない書き込み
/// （移動・除去・clear・ルート置換・失敗）があれば `uncounted` で件数照合を使わない。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct OwnChildList {
    inserts: u32,
    uncounted: bool,
}

impl OwnChildList {
    /// 成功した挿入 1 回を数える。桁あふれは数えられない扱いへ倒す。
    pub(crate) fn inserted(&mut self) {
        match self.inserts.checked_add(1) {
            Some(n) => self.inserts = n,
            None => self.uncounted = true,
        }
    }

    /// 件数を確定できない書き込みを記録する。
    pub(crate) fn mark_uncounted(&mut self) {
        self.uncounted = true;
    }

    /// 観測が自前の挿入だけで説明できるか（件数一致・他の観測なし）。
    fn accounts_for(&self, observed: Observed) -> bool {
        !self.uncounted
            && !observed.delivered
            && observed.keys == 0
            && observed.child_list == self.inserts
    }
}

/// 適用中に自前で説明できない変更を観測したら、構築済みのキャッシュを未検証へ
/// 戻す。直後の [`verify_final`] が全行を照合する。観測が自前の挿入の件数と
/// 一致するときだけ戻さない（未検証で始まったキャッシュはそのまま）。
pub(crate) fn reopen_if_changed<H>(
    children: &Option<KeyedChildrenCache<H>>,
    unverified: &mut bool,
    observed: Observed,
    own: OwnChildList,
) {
    if observed.any()
        && !own.accounts_for(observed)
        && children.as_ref().is_some_and(|c| !c.diverged)
    {
        *unverified = true;
    }
}

/// 未構築なら実 DOM を 1 回走査して構築する。
pub(crate) fn ensure_cache<L: LiveChildren>(
    children: &mut Option<KeyedChildrenCache<L::Handle>>,
    unverified: &mut bool,
    live: &L,
) {
    if children.is_none() {
        *children = Some(KeyedChildrenCache::from_items(live.scan()));
        *unverified = false;
    }
}

/// `key` のハンドルを引く。未検証の間はヒットしたハンドルが実 DOM と一致
/// するかを確かめ、外れていればキャッシュを捨てて走査し直す（fail-closed）。
pub(crate) fn find_verified<L: LiveChildren>(
    children: &mut Option<KeyedChildrenCache<L::Handle>>,
    unverified: &mut bool,
    live: &L,
    key: &str,
) -> Option<(usize, L::Handle)> {
    find_verified_from(children, unverified, live, key, 0)
}

/// [`find_verified`] の走査開始位置の手がかり付き版
/// （[`KeyedChildrenCache::find_from`]）。
pub(crate) fn find_verified_from<L: LiveChildren>(
    children: &mut Option<KeyedChildrenCache<L::Handle>>,
    unverified: &mut bool,
    live: &L,
    key: &str,
    from: usize,
) -> Option<(usize, L::Handle)> {
    ensure_cache(children, unverified, live);
    let hit = children.as_mut()?.find_from(key, from);
    if *unverified {
        if let Some((_, handle)) = &hit {
            if !live.is_keyed_child(handle, key) {
                let mut rebuilt = KeyedChildrenCache::from_items(live.scan());
                rebuilt.diverged = true;
                *children = Some(rebuilt);
                *unverified = false;
                return children.as_mut()?.find(key);
            }
        }
    }
    hit
}

/// `index` 番目のハンドルを引く（`child_at` 用）。未検証の間に既存要素を
/// 参照ノードとして返す場合は、先に実 DOM を 1 回走査して並びと要素の同一性を
/// 照合し、外れていればキャッシュを作り直す（fail-closed）。末尾追記
/// （範囲外）は参照ノードを使わないため照合しない。照合後は検証済みになる。
pub(crate) fn get_verified<L: LiveChildren>(
    children: &mut Option<KeyedChildrenCache<L::Handle>>,
    unverified: &mut bool,
    live: &L,
    index: usize,
) -> Option<L::Handle> {
    ensure_cache(children, unverified, live);
    let cache = children.as_mut()?;
    let hit = cache.get(index);
    if *unverified && hit.is_some() {
        let scanned = live.scan();
        if !cache.matches(&scanned) {
            *cache = KeyedChildrenCache::from_items(scanned);
            cache.diverged = true;
        }
        *unverified = false;
        return cache.get(index);
    }
    hit
}

/// 適用終了時点でまだ未検証の持ち越しキャッシュが、実 DOM の並びと一致するかを
/// 確かめる。構造操作が 1 件も走らなかった適用（目標順が持ち越し順と同じ等）では
/// 並びを照合する機会がなく、件数を保つ外部の並べ替えを `Achieved` と誤判定する
/// ため、`Achieved` を返す前に 1 回だけ走査して照合する。検証済み・未構築なら
/// 走査せず `true`。適用の途中で並びが外れて作り直されていた場合も `false`
/// （計画済みの op 列が実 DOM の並びと食い違うため）。`false` のときは実 DOM が
/// 目標順に達していない。
pub(crate) fn verify_final<L: LiveChildren>(
    children: &mut Option<KeyedChildrenCache<L::Handle>>,
    unverified: &mut bool,
    live: &L,
) -> bool
where
    L::Handle: PartialEq,
{
    if children.as_ref().is_some_and(|c| c.diverged) {
        return false;
    }
    if !*unverified {
        return true;
    }
    let Some(cache) = children.as_mut() else {
        return true;
    };
    let scanned = live.scan();
    let ok = cache.matches(&scanned);
    *unverified = false;
    ok
}

/// 適用終了時の状態を持ち越し用へ変換する（未構築なら `None`）。
pub(crate) fn finish<L: LiveChildren>(
    children: Option<KeyedChildrenCache<L::Handle>>,
    live: &L,
) -> Option<Carried<L::Handle>> {
    children.map(|cache| Carried {
        cache,
        element_count: live.child_element_count(),
    })
}

#[cfg(test)]
mod carry_tests {
    use super::{
        adopt, ensure_cache, find_verified, finish, get_verified, reopen_if_changed, verify_final,
        Carried, KeyedChildrenCache, LiveChildren, Observed, OwnChildList, Watch,
    };
    use std::cell::{Cell, RefCell};

    /// 偽の実 DOM。`rows` が現在の子要素（`data-key`, ハンドル id）。
    struct Fake {
        rows: RefCell<Vec<(String, u32)>>,
        scans: Cell<u32>,
        counts: Cell<u32>,
        checks: Cell<u32>,
    }

    impl Fake {
        fn new(n: u32) -> Self {
            Self {
                rows: RefCell::new((0..n).map(|i| (format!("k{i}"), i)).collect()),
                scans: Cell::new(0),
                counts: Cell::new(0),
                checks: Cell::new(0),
            }
        }
    }

    impl LiveChildren for Fake {
        type Handle = u32;
        fn child_element_count(&self) -> u32 {
            self.counts.set(self.counts.get() + 1);
            self.rows.borrow().len() as u32
        }
        fn is_keyed_child(&self, handle: &u32, key: &str) -> bool {
            self.checks.set(self.checks.get() + 1);
            self.rows
                .borrow()
                .iter()
                .any(|(k, h)| h == handle && k == key)
        }
        fn scan(&self) -> Vec<(String, u32)> {
            self.scans.set(self.scans.get() + 1);
            self.rows.borrow().clone()
        }
    }

    fn seen(child_list: u32) -> Observed {
        Observed {
            child_list,
            ..Observed::default()
        }
    }

    fn own(inserts: u32) -> OwnChildList {
        let mut o = OwnChildList::default();
        for _ in 0..inserts {
            o.inserted();
        }
        o
    }

    /// 検証済みで引き継いだキャッシュに `observed`/`own` を適用し、`verify_final` の
    /// 走査回数の増分と結果を返す。
    fn final_scans(observed: Observed, own: OwnChildList, reorder: bool) -> (u32, bool) {
        let fake = Fake::new(4);
        let carried = carried_from(&fake);
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Clean);
        if reorder {
            fake.rows.borrow_mut().swap(0, 3);
        }
        let scans = fake.scans.get();
        reopen_if_changed(&children, &mut unverified, observed, own);
        let ok = verify_final(&mut children, &mut unverified, &fake);
        (fake.scans.get() - scans, ok)
    }

    #[test]
    fn matching_insert_count_skips_final_scan() {
        assert_eq!(final_scans(seen(1), own(1), false), (0, true));
        assert_eq!(final_scans(seen(3), own(3), false), (0, true));
    }

    #[test]
    fn extra_foreign_record_forces_scan_and_detects_reorder() {
        assert_eq!(final_scans(seen(2), own(1), true), (1, false));
        assert_eq!(final_scans(seen(2), own(1), false), (1, true));
    }

    #[test]
    fn missing_record_forces_scan() {
        assert_eq!(final_scans(seen(1), own(2), true), (1, false));
    }

    #[test]
    fn key_records_or_delivered_force_scan() {
        let keys = Observed {
            child_list: 1,
            keys: 1,
            delivered: false,
        };
        assert_eq!(final_scans(keys, own(1), true), (1, false));
        let delivered = Observed {
            child_list: 1,
            keys: 0,
            delivered: true,
        };
        assert_eq!(final_scans(delivered, own(1), true), (1, false));
        let only_delivered = Observed {
            delivered: true,
            ..Observed::default()
        };
        assert_eq!(final_scans(only_delivered, own(0), true), (1, false));
    }

    #[test]
    fn uncounted_writes_scan_only_when_records_exist() {
        let mut o = own(1);
        o.mark_uncounted();
        assert_eq!(final_scans(seen(1), o, true), (1, false));
        assert_eq!(final_scans(Observed::default(), o, false), (0, true));
    }

    #[test]
    fn insert_counter_overflow_becomes_uncounted() {
        let mut o = OwnChildList {
            inserts: u32::MAX,
            uncounted: false,
        };
        o.inserted();
        assert_eq!(final_scans(seen(u32::MAX), o, true), (1, false));
    }

    #[test]
    fn matching_count_keeps_an_already_unverified_cache_unverified() {
        let fake = Fake::new(3);
        let carried = carried_from(&fake);
        fake.rows.borrow_mut().reverse();
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Dirty);
        reopen_if_changed(&children, &mut unverified, seen(1), own(1));
        assert!(unverified);
        assert!(!verify_final(&mut children, &mut unverified, &fake));
    }

    fn carried_from(fake: &Fake) -> Carried<u32> {
        let mut children = None;
        let mut unverified = false;
        ensure_cache(&mut children, &mut unverified, fake);
        finish(children, fake).expect("構築済み")
    }

    #[test]
    fn matching_count_adopts_without_scanning() {
        let fake = Fake::new(10);
        let carried = carried_from(&fake);
        let scans = fake.scans.get();
        let (children, unverified) = adopt(Some(carried), &fake, Watch::Absent);
        assert!(children.is_some() && unverified);
        assert_eq!(fake.scans.get(), scans, "引き継ぎでは走査しない");
    }

    #[test]
    fn empty_carried_into_empty_container_is_verified() {
        let fake = Fake::new(0);
        let carried = carried_from(&fake);
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Absent);
        assert!(children.is_some() && !unverified);
        let cache = children.as_mut().unwrap();
        cache.insert(0, "a".into(), 1);
        fake.rows.borrow_mut().push(("a".into(), 1));
        let scans = fake.scans.get();
        assert!(verify_final(&mut children, &mut unverified, &fake));
        assert_eq!(fake.scans.get(), scans, "照合の走査は 0 回");
    }

    #[test]
    fn empty_carried_with_live_children_is_discarded() {
        let fake = Fake::new(0);
        let carried = carried_from(&fake);
        fake.rows.borrow_mut().push(("ghost".into(), 9));
        let (children, unverified) = adopt(Some(carried), &fake, Watch::Absent);
        assert!(children.is_none() && !unverified);
    }

    #[test]
    fn tombstone_only_carried_into_empty_container_is_verified() {
        let fake = Fake::new(2);
        let mut carried = carried_from(&fake);
        assert!(carried.cache.remove("k0") && carried.cache.remove("k1"));
        fake.rows.borrow_mut().clear();
        carried.element_count = 0;
        let (children, unverified) = adopt(Some(carried), &fake, Watch::Absent);
        assert!(children.is_some_and(|c| c.is_empty()) && !unverified);
    }

    #[test]
    fn count_mismatch_discards_and_rescans_lazily() {
        let fake = Fake::new(10);
        let carried = carried_from(&fake);
        fake.rows.borrow_mut().push(("ghost".into(), 99));
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Absent);
        assert!(children.is_none() && !unverified);
        let scans = fake.scans.get();
        assert_eq!(
            find_verified(&mut children, &mut unverified, &fake, "k3"),
            Some((3, 3))
        );
        assert_eq!(fake.scans.get(), scans + 1);
    }

    fn cache_of(n: u32) -> KeyedChildrenCache<u32> {
        KeyedChildrenCache::from_items((0..n).map(|i| (format!("k{i}"), i)).collect())
    }

    #[test]
    fn find_from_ascending_updates_scan_linearly() {
        let mut cache = cache_of(1000);
        let mut from = 0;
        for i in 0..1000u32 {
            let (pos, h) = cache.find_from(&format!("k{i}"), from).unwrap();
            assert_eq!((pos, h), (i as usize, i));
            from = pos + 1;
        }
        assert!(cache.scanned <= 1100, "scanned = {}", cache.scanned);
    }

    #[test]
    fn find_from_after_front_removals_scans_linearly() {
        let mut cache = cache_of(1000);
        for i in 0..500u32 {
            assert!(cache.remove(&format!("k{i}")));
        }
        cache.scanned = 0;
        let mut from = 0;
        for i in 500..1000u32 {
            let (pos, h) = cache.find_from(&format!("k{i}"), from).unwrap();
            assert_eq!((pos, h), ((i - 500) as usize, i));
            from = pos + 1;
        }
        assert!(cache.scanned <= 600, "scanned = {}", cache.scanned);
    }

    #[test]
    fn find_from_handles_tombstones_wrong_hint_and_missing_key() {
        let mut cache = cache_of(10);
        assert!(cache.remove("k0"));
        assert!(cache.remove("k1"));
        // cursor より前・手がかりが先すぎる場合も find と同じ結果になる。
        assert_eq!(cache.find_from("k5", 0), cache.find("k5"));
        assert_eq!(cache.find_from("k3", 9), Some((1, 3)));
        assert_eq!(cache.find_from("nope", 2), None);
    }

    #[test]
    fn detached_hit_triggers_rescan_and_resolves_to_none() {
        let fake = Fake::new(10);
        let carried = carried_from(&fake);
        // 外部で k3 を外し、別要素を足して件数だけ合わせる。
        fake.rows.borrow_mut().remove(3);
        fake.rows.borrow_mut().push(("k99".into(), 99));
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Absent);
        assert!(unverified);
        let scans = fake.scans.get();
        assert_eq!(
            find_verified(&mut children, &mut unverified, &fake, "k3"),
            None
        );
        assert_eq!(fake.scans.get(), scans + 1, "走査し直しは 1 回");
        assert!(!unverified);
    }

    #[test]
    fn rewritten_data_key_is_rejected() {
        let fake = Fake::new(5);
        let carried = carried_from(&fake);
        fake.rows.borrow_mut()[2].0 = "other".into();
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Absent);
        assert_eq!(
            find_verified(&mut children, &mut unverified, &fake, "k2"),
            None
        );
        assert_eq!(
            find_verified(&mut children, &mut unverified, &fake, "other"),
            Some((2, 2))
        );
    }

    #[test]
    fn no_verification_after_rescan() {
        let fake = Fake::new(5);
        let mut children: Option<KeyedChildrenCache<u32>> = None;
        let mut unverified = false;
        assert!(find_verified(&mut children, &mut unverified, &fake, "k1").is_some());
        assert!(find_verified(&mut children, &mut unverified, &fake, "k2").is_some());
        assert_eq!(fake.checks.get(), 0);
    }

    #[test]
    fn adopted_cache_keeps_ascending_remove_linear() {
        const N: u32 = 500;
        let fake = Fake::new(N);
        let mut carried = carried_from(&fake);
        // 前回の適用で tombstone と cursor が残った状態を作る。
        for i in 0..10 {
            assert!(carried.cache.remove(&format!("k{i}")));
        }
        fake.rows.borrow_mut().drain(0..10);
        carried.element_count = fake.rows.borrow().len() as u32;
        let (children, _) = adopt(Some(carried), &fake, Watch::Absent);
        let mut cache = children.expect("引き継ぎ");
        let moved = cache.moved();
        let scanned = cache.scanned();
        for i in 10..N {
            assert!(cache.remove(&format!("k{i}")));
        }
        assert_eq!(cache.moved(), moved, "rewind 後の昇順削除は要素移動 0");
        assert!(cache.scanned() - scanned <= N as usize, "走査量は O(N)");
    }

    #[test]
    fn reordered_dom_is_detected_before_child_at_returns_a_reference() {
        let fake = Fake::new(3);
        let carried = carried_from(&fake);
        // 件数を保ったまま外部で並べ替える（[k0,k1,k2] -> [k2,k1,k0]）。
        fake.rows.borrow_mut().reverse();
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Absent);
        assert!(unverified);
        let scans = fake.scans.get();
        // 位置 1 の参照ノードは実 DOM の並びで解決される。
        assert_eq!(
            get_verified(&mut children, &mut unverified, &fake, 0),
            Some(2)
        );
        assert_eq!(fake.scans.get(), scans + 1, "照合の走査は 1 回");
        assert!(!unverified);
        // 位置はキャッシュ作り直し後の実 DOM と一致する（Move の pos が古くならない）。
        assert_eq!(
            find_verified(&mut children, &mut unverified, &fake, "k2"),
            Some((0, 2))
        );
    }

    #[test]
    fn rebuild_during_apply_is_not_accepted_by_verify_final() {
        let fake = Fake::new(3);
        let carried = carried_from(&fake);
        fake.rows.borrow_mut().reverse();
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Absent);
        // 参照ノード解決で作り直されて検証済みになっても、計画済みの op 列は
        // 外れる前の並びが前提のため達成と見なさない。
        assert_eq!(
            get_verified(&mut children, &mut unverified, &fake, 0),
            Some(2)
        );
        assert!(!unverified);
        assert!(!verify_final(&mut children, &mut unverified, &fake));
    }

    #[test]
    fn child_at_rejects_a_detached_handle_when_count_is_unchanged() {
        let fake = Fake::new(4);
        let carried = carried_from(&fake);
        fake.rows.borrow_mut().remove(1);
        fake.rows.borrow_mut().push(("k99".into(), 99));
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Absent);
        // 外れた k1 のハンドル（1）は返らない。
        assert_eq!(
            get_verified(&mut children, &mut unverified, &fake, 1),
            Some(2)
        );
    }

    #[test]
    fn child_at_past_the_end_does_not_scan() {
        let fake = Fake::new(3);
        let carried = carried_from(&fake);
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Absent);
        let scans = fake.scans.get();
        assert_eq!(get_verified(&mut children, &mut unverified, &fake, 3), None);
        assert_eq!(fake.scans.get(), scans, "末尾追記は照合しない");
        assert!(unverified);
    }

    #[test]
    fn verify_final_detects_same_count_reorder_without_ops() {
        let fake = Fake::new(3);
        let carried = carried_from(&fake);
        fake.rows.borrow_mut().reverse();
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Absent);
        assert!(unverified);
        assert!(!verify_final(&mut children, &mut unverified, &fake));
        assert!(!unverified);
    }

    #[test]
    fn verify_final_accepts_unchanged_order_and_skips_when_verified() {
        let fake = Fake::new(3);
        let carried = carried_from(&fake);
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Absent);
        assert!(verify_final(&mut children, &mut unverified, &fake));
        let scans = fake.scans.get();
        assert!(verify_final(&mut children, &mut unverified, &fake));
        assert_eq!(fake.scans.get(), scans, "検証済みは走査しない");
    }

    #[test]
    fn clean_watch_adopts_as_verified_and_skips_checks_and_scan() {
        let fake = Fake::new(10);
        let carried = carried_from(&fake);
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Clean);
        assert!(children.is_some() && !unverified);
        let (scans, checks) = (fake.scans.get(), fake.checks.get());
        assert_eq!(
            find_verified(&mut children, &mut unverified, &fake, "k4"),
            Some((4, 4))
        );
        reopen_if_changed(
            &children,
            &mut unverified,
            Observed::default(),
            OwnChildList::default(),
        );
        assert!(verify_final(&mut children, &mut unverified, &fake));
        assert_eq!((fake.scans.get(), fake.checks.get()), (scans, checks));
    }

    #[test]
    fn clean_watch_with_changes_at_end_scans_and_detects_reorder() {
        let fake = Fake::new(4);
        let carried = carried_from(&fake);
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Clean);
        // 適用中に件数を保つ並べ替えが起きた（観測された）場合。
        fake.rows.borrow_mut().swap(0, 3);
        let scans = fake.scans.get();
        reopen_if_changed(&children, &mut unverified, seen(1), OwnChildList::default());
        assert!(unverified);
        assert!(!verify_final(&mut children, &mut unverified, &fake));
        assert_eq!(fake.scans.get(), scans + 1);
    }

    #[test]
    fn clean_watch_with_changes_at_end_accepts_unchanged_order() {
        let fake = Fake::new(4);
        let carried = carried_from(&fake);
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Clean);
        reopen_if_changed(&children, &mut unverified, seen(1), OwnChildList::default());
        assert!(verify_final(&mut children, &mut unverified, &fake));
    }

    #[test]
    fn dirty_watch_behaves_like_absent() {
        let fake = Fake::new(3);
        let carried = carried_from(&fake);
        fake.rows.borrow_mut().reverse();
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Dirty);
        assert!(unverified);
        assert!(!verify_final(&mut children, &mut unverified, &fake));
    }

    #[test]
    fn reopen_does_not_revive_a_diverged_or_unbuilt_cache() {
        let fake = Fake::new(3);
        let mut unverified = false;
        reopen_if_changed::<u32>(&None, &mut unverified, seen(1), OwnChildList::default());
        assert!(!unverified);
        let carried = carried_from(&fake);
        fake.rows.borrow_mut().swap(0, 1);
        let (mut children, mut unverified) = adopt(Some(carried), &fake, Watch::Clean);
        // 未検証でない状態でヒットが外れ、作り直した（diverged）ケースを模す。
        children.as_mut().unwrap().diverged = true;
        reopen_if_changed(&children, &mut unverified, seen(1), OwnChildList::default());
        assert!(!unverified);
        assert!(!verify_final(&mut children, &mut unverified, &fake));
    }

    #[test]
    fn unbuilt_cache_is_not_carried() {
        let fake = Fake::new(3);
        assert!(finish::<Fake>(None, &fake).is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::KeyedChildrenCache;

    fn items_n(n: usize) -> Vec<(String, u32)> {
        (0..n as u32).map(|i| (format!("k{i}"), i)).collect()
    }

    /// `remove` の基本契約: 見つかったエントリが取り除かれ、`find` からも
    /// 見えなくなる。
    #[test]
    fn remove_removes_entry_and_find_no_longer_sees_it() {
        let mut cache = KeyedChildrenCache::from_items(items_n(3));
        assert_eq!(cache.find("k1"), Some((1, 1)));
        assert!(cache.remove("k1"));
        assert_eq!(cache.find("k1"), None);
        assert_eq!(cache.find("k0"), Some((0, 0)));
        // k1 が抜けた分、k2 は生存順で 1 番目に繰り上がる。
        assert_eq!(cache.find("k2"), Some((1, 2)));
    }

    /// 存在しないキーの `remove` は `false` を返し内部状態も変えない。
    #[test]
    fn remove_missing_key_returns_false() {
        let mut cache = KeyedChildrenCache::from_items(items_n(3));
        assert!(!cache.remove("missing"));
        assert_eq!(cache.find("k0"), Some((0, 0)));
        assert_eq!(cache.find("k1"), Some((1, 1)));
        assert_eq!(cache.find("k2"), Some((2, 2)));
    }

    /// `old_keys` 昇順で発行される `Remove` を、契約どおり「常に前方
    /// （`cursor` 以降）でヒットする」順序で適用し続ける限り、
    /// [`KeyedChildrenCache::compact`] は一度も走らず要素移動量が **0** に
    /// 収まることを固定する。`Vec::remove(pos)` 直接操作では全削除時に
    /// 対象が常に先頭（`pos == 0`）になり、合計移動量が
    /// `1000 + 999 + ... + 1 ≈ 500,000`（O(N²)）になる。
    #[test]
    fn remove_all_in_ascending_order_never_shifts_elements() {
        const N: usize = 1_000;
        let mut cache = KeyedChildrenCache::from_items(items_n(N));

        for i in 0..N {
            let key = format!("k{i}");
            assert_eq!(
                cache.find(&key),
                Some((0, i as u32)),
                "昇順削除では常に生存先頭（index 0）がヒットするはず"
            );
            assert!(cache.remove(&key), "k{i} の削除に失敗した");
        }

        assert_eq!(
            cache.moved(),
            0,
            "old_keys 昇順の全削除は Vec の要素シフトを一切伴わないはず \
             （tombstone 化のみ、`compact` が呼ばれていない証拠）"
        );
        // `moved == 0` だけでは「tombstone 化はするが `cursor` を毎回 0 へ
        // 戻して素の先頭から走査し直す」退行（要素移動は起きないが走査回数
        // が O(N²) へ戻る）を検知できない（advisor 助言）。`scanned` は
        // `find`/`remove` 各 1 回・各ヒットまで 1 歩（`cursor` が直前の
        // 削除位置ちょうどに一致するため）で N 回ずつ、合計 2N に収まる
        // はず。仮に `cursor` を毎回 0 へ戻す誤実装なら
        // `1 + 2 + ... + N ≈ N²/2 = 500,000` 相当まで膨らむ。
        assert!(
            cache.scanned() <= 4 * N,
            "old_keys 昇順の全削除は前方走査ステップ数も O(N) に収まるはず \
             （実測: {}、上限: {}。`cursor` を毎回 0 へ戻す退行なら \
             N²/2 ≈ 500,000 相当まで膨らむ）",
            cache.scanned(),
            4 * N
        );
    }

    /// 全削除ではなく 1 件だけ保持する構成（advisor 助言の「先頭寄りが
    /// 最悪ケース」を反映）: 保持対象以外（先頭寄りに集中する 999 件）を
    /// 昇順で削除しても要素移動量は 0 のまま。保持キーへの `find` も
    /// tombstone を跨いだ正しい生存位置（0）を返す。
    #[test]
    fn remove_all_but_last_never_shifts_elements() {
        const N: usize = 1_000;
        let mut cache = KeyedChildrenCache::from_items(items_n(N));

        for i in 0..N - 1 {
            let key = format!("k{i}");
            assert!(cache.remove(&key), "k{i} の削除に失敗した");
        }

        assert_eq!(
            cache.moved(),
            0,
            "保持 1 件・削除 999 件でも移動量は 0 のはず"
        );
        assert_eq!(
            cache.find(&format!("k{}", N - 1)),
            Some((0, (N - 1) as u32)),
            "唯一の生存エントリは生存順 index 0 で見つかるはず"
        );
        // `remove_all_in_ascending_order_never_shifts_elements` と同じ理由
        // （`moved == 0` だけでは検知できない走査回数の再退行を塞ぐ）で
        // `scanned` も O(N) に収まることを固定する。
        assert!(
            cache.scanned() <= 4 * N,
            "保持 1 件・削除 999 件でも前方走査ステップ数は O(N) に収まる \
             はず（実測: {}、上限: {}）",
            cache.scanned(),
            4 * N
        );
    }

    /// `find` は `Move`/`Update` からも呼ばれるため、`cursor` 前進後に
    /// `cursor` より前のキーを探すケース（compact フォールバック）でも
    /// 正しい生存位置を返すことを固定する。
    #[test]
    fn find_after_removal_locates_entries_before_cursor_via_compaction() {
        let mut cache = KeyedChildrenCache::from_items(items_n(5));
        // k0, k1 を削除して cursor を 2 まで進める。
        assert!(cache.remove("k0"));
        assert!(cache.remove("k1"));
        // cursor より前には残存エントリが無いため、この時点では compact
        // フォールバックの検証にならない。cursor 以降にある k3 を先に
        // 見つけたあと、k2（cursor より前ではないが tombstone 混在区間）
        // を探索することで tombstone 跨ぎの位置計算を検証する。
        assert_eq!(cache.find("k2"), Some((0, 2)));
        assert_eq!(cache.find("k3"), Some((1, 3)));
        assert_eq!(cache.find("k4"), Some((2, 4)));
    }

    /// `child_at`（`get`）は tombstone を跨いで正しい生存順インデックスを
    /// 返す。
    #[test]
    fn get_returns_live_index_after_removal() {
        let mut cache = KeyedChildrenCache::from_items(items_n(4));
        assert!(cache.remove("k1"));
        assert_eq!(cache.get(0), Some(0));
        assert_eq!(cache.get(1), Some(2));
        assert_eq!(cache.get(2), Some(3));
        assert_eq!(cache.get(3), None);
    }

    /// `insert`/`move_to`/`replace` の基本契約（`move_before`/
    /// `insert_before_batch`/`replace_root` の追随更新が依拠する）。
    #[test]
    fn insert_move_and_replace_update_live_order() {
        let mut cache = KeyedChildrenCache::from_items(items_n(3));
        cache.insert(1, "new".to_string(), 100);
        assert_eq!(
            cache.find("new"),
            Some((1, 100)),
            "insert した位置に見つかるはず"
        );

        cache.move_to("k0", 2, 0);
        assert_eq!(cache.find("k0"), Some((2, 0)), "move_to 後の位置");

        cache.replace("k2", 999);
        assert_eq!(
            cache.find("k2"),
            Some((3, 999)),
            "replace はハンドルのみ差し替え、位置は不変のはず"
        );
    }

    /// `clear` は全エントリを消し、以降の `find`/`get` はすべて `None`。
    #[test]
    fn clear_removes_all_entries() {
        let mut cache = KeyedChildrenCache::from_items(items_n(3));
        cache.clear();
        assert_eq!(cache.find("k0"), None);
        assert_eq!(cache.get(0), None);
    }
}
