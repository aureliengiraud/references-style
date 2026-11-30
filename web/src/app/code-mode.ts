import { Component, DestroyRef, computed, inject, signal } from '@angular/core';
import { MatButtonModule } from '@angular/material/button';
import { Coeur, Suite, Tableau } from './coeur';
import { Langue } from './langue';

/** Les périodes, en secondes en arrière ; 0 : tout le journal. */
const PERIODES = { jour: 86400, semaine: 7 * 86400, tout: 0 };
type Periode = keyof typeof PERIODES;
/** Le signe d'une catégorie de commandes, et celui d'un résultat. Les catégories et les rôles viennent du cœur sous leur mot anglais. */
const SIGNES: Record<string, string> = { read: '👀', propose: '💡', deposit: '📤', edit: '✂️', ok: '✅', refuse: '⛔', erreur: '⚠️' };
/** Ce que le journal note quand l'appelant n'a pas dit quelque chose de lui. */
const INCONNU = 'inconnu';

/**
 * L'écran « Code mode » : les IA et les autres outils qui sont venus se servir ici, lus dans le journal de ce PC,
 * et de quoi en brancher un. Les mêmes parties que dans les autres outils de la suite.
 */
@Component({
  selector: 'app-code-mode',
  imports: [MatButtonModule],
  template: `
    <header class="entre">
      <div class="colonne serre large">
        <h1>{{ m().codeMode }}</h1>
        <p class="doux">{{ m().codeModeResume }}</p>
      </div>
      <button matButton="filled" type="button" [attr.aria-expanded]="ouvert()" (click)="ouvert.set(!ouvert())">🔌 {{ m().brancherUnOutil }}</button>
    </header>

    @if (ouvert() && suite(); as s) {
      <section [attr.aria-label]="m().brancherUnOutil" class="carte teinte colonne">
        <fieldset class="colonne serre">
          <legend>
            <h2>{{ m().quelOutil }}</h2>
          </legend>
          <div class="ligne">
            @for (o of s.outils; track o.code) {
              <button type="button" class="filtre" [attr.aria-pressed]="outil() === o.code" (click)="choisir(o.code, o.role)">{{ o.emoji }} {{ o.nom }}</button>
            }
          </div>
        </fieldset>

        @if (outil()) {
          <fieldset class="colonne serre">
            <legend>
              <h2>{{ m().sonRole }}</h2>
            </legend>
            <div class="ligne">
              @for (r of s.roles; track r.nom) {
                <button type="button" class="filtre" [attr.aria-pressed]="role() === r.nom" (click)="choisir(outil(), r.nom)">{{ r.nom }}</button>
              }
            </div>
            <p class="doux">{{ m().rolesExpliques[role()] }}</p>
          </fieldset>

          <fieldset class="colonne serre">
            <legend>
              <h2>{{ m().ceQuIlPeutFaire }}</h2>
            </legend>
            <p class="doux">{{ m().nCommandesSur(ouvertes(), toutes()) }}</p>
            <ul class="colonne serre">
              @for (c of s.categories; track c.nom) {
                <li class="ligne">
                  <strong>{{ signes[c.nom] }} {{ m().categoriesDeCommandes[c.nom] }}</strong>
                  <span class="puce" [class.bleue]="ouvre(c.nom)">{{ ouvre(c.nom) ? m().autorise : m().ferme }}</span>
                  @for (commande of c.commandes; track commande) {
                    <span class="puce doux">{{ commande }}</span>
                  }
                </li>
              }
            </ul>
          </fieldset>

          <fieldset class="colonne serre">
            <legend>
              <h2>{{ m().leBrancher }}</h2>
            </legend>
            <code class="a-copier">{{ ligne() }}</code>
            <div class="ligne">
              <button matButton="filled" type="button" (click)="copier(ligne())">{{ m().copier }}</button>
              <button matButton="outlined" type="button" (click)="copier(pourClaudeCode())">{{ m().copierPourClaudeCode }}</button>
            </div>
            @if (copie(); as fait) {
              <p role="status" class="fait">{{ m().copies[fait] }}</p>
            }
            <p class="doux">{{ m().surCePC }} {{ ouvre('propose') ? m().peutFaireVenir : m().rienNeSort }}</p>
          </fieldset>
        }
      </section>
    }

    @if (tableau(); as t) {
      <div role="group" [attr.aria-label]="m().periode" class="ligne">
        @for (p of periodes; track p) {
          <button type="button" class="filtre" [attr.aria-pressed]="periode() === p" (click)="voir(p)">{{ m().periodes[p] }}</button>
        }
      </div>

      <ul [attr.aria-label]="m().lesChiffres" class="grille images">
        <li class="carte colonne serre">
          <span class="doux">📞 {{ m().appels }}</span>
          <strong class="chiffre">{{ t.chiffres.appels }}</strong>
          <span class="doux">{{ m().auTotal(t.chiffres.total) }}</span>
        </li>
        <li class="carte colonne serre">
          <span class="doux">🤖 {{ m().iaDifferentes }}</span>
          <strong class="chiffre">{{ t.chiffres.ia }}</strong>
          <span class="doux">{{ noms('ia') }}</span>
        </li>
        <li class="carte colonne serre">
          <span class="doux">🧩 {{ m().outilsServis }}</span>
          <strong class="chiffre">{{ t.chiffres.outils }}</strong>
          <span class="doux">{{ noms('pour') }}</span>
        </li>
        <li class="carte colonne serre">
          <span class="doux">📥 {{ m().elementsPris }}</span>
          <strong class="chiffre">{{ t.chiffres.pris }}</strong>
          <span class="doux">{{ m().lusOuTrouves }}</span>
        </li>
        <li class="carte colonne serre">
          <span class="doux">📤 {{ m().fichiersDeposes }}</span>
          <strong class="chiffre">{{ t.chiffres.deposes }}</strong>
          <span class="doux">💡 {{ m().nPropositions(t.chiffres.propositions) }}</span>
        </li>
        <li class="carte colonne serre">
          <span class="doux">⛔ {{ m().refus }}</span>
          <strong class="chiffre">{{ t.chiffres.refus }}</strong>
          <span class="doux">{{ m().horsDeLeurRole }}</span>
        </li>
      </ul>

      @if (!t.chiffres.total) {
        <p class="carte pointille">{{ m().personneEncore }}</p>
      }

      <section [attr.aria-label]="m().quiEstVenu" class="colonne">
        <h2>{{ m().quiEstVenu }}</h2>
        <ul class="grille">
          @for (v of t.venus; track v.pour + ' ' + v.ia) {
            <li class="carte colonne serre">
              <div class="entre">
                <strong>{{ nomDe(v.pour) }}</strong>
                <span class="puce" [title]="heure(v.t)">{{ m().ilYA(maintenant() - v.t) }}</span>
              </div>
              <span class="doux">{{ m().avec(v.ia === inconnu ? m().iaNonPresentee : v.ia) }}</span>
              <p>{{ v.raison === inconnu ? m().pasDitPourquoi : v.raison }}</p>
              <p class="doux">{{ bilan(v) }}</p>
            </li>
          } @empty {
            <li class="doux">{{ m().personneSurLaPeriode }}</li>
          }
        </ul>
      </section>

      <section [attr.aria-label]="m().parReference" class="colonne">
        <h2>{{ m().parReference }}</h2>
        <ul class="colonne">
          @for (r of t.projets; track r.code) {
            <li class="colonne serre">
              <div class="entre">
                <span
                  ><strong>{{ r.code }}</strong> {{ r.titre || m().referencePartie }}</span
                >
                <span class="doux">{{ m().nAppels(r.appels) }}</span>
              </div>
              <span class="parts" aria-hidden="true">
                @for (p of r.par; track p.pour) {
                  <span [style.flex-grow]="p.appels"></span>
                }
              </span>
              <span class="doux">{{ pourQui(r.par) }}</span>
            </li>
          }
        </ul>
        @if (!t.projets.length) {
          <p class="doux">{{ m().aucuneReferenceVisee }}</p>
        }
        @if (t.sans_projet) {
          <p class="doux">📋 {{ m().sansReference(t.sans_projet) }}</p>
        }
      </section>

      <section [attr.aria-label]="m().leFilDesAppels" class="colonne">
        <h2>{{ m().leFilDesAppels }}</h2>
        @if (t.fil.length) {
          <div class="defile">
            <table class="tableau">
              <thead>
                <tr>
                  @for (colonne of m().colonnesDuFil; track colonne) {
                    <th scope="col">{{ colonne }}</th>
                  }
                </tr>
              </thead>
              <tbody>
                @for (a of t.fil; track a.id) {
                  <tr>
                    <td>{{ a.id }}</td>
                    <td>
                      <span [title]="heure(a.t)">{{ m().ilYA(maintenant() - a.t) }}</span>
                    </td>
                    <td>{{ a.ia === inconnu ? m().nonPresente : a.ia }}</td>
                    <td>{{ a.pour === inconnu ? m().nonPresente : a.pour }}</td>
                    <td>{{ a.projet ?? '–' }}</td>
                    <td>{{ signes[a.categorie] }} {{ a.commande }}</td>
                    <td>{{ m().pris(a.pris) }}</td>
                    <td>{{ signes[a.resultat] }} {{ m().resultats[a.resultat] ?? a.resultat }}</td>
                  </tr>
                }
              </tbody>
            </table>
          </div>
        } @else {
          <p class="doux">{{ m().aucunAppel }}</p>
        }
      </section>
    }
  `,
})
export class CodeMode {
  private readonly coeur = inject(Coeur);
  protected readonly m = inject(Langue).mots;
  protected readonly signes = SIGNES;
  protected readonly inconnu = INCONNU;
  protected readonly periodes = Object.keys(PERIODES) as Periode[];
  protected readonly periode = signal<Periode>('jour');
  protected readonly tableau = signal<Tableau | null>(null);
  protected readonly suite = signal<Suite | null>(null);
  /** L'heure de la dernière lecture, en secondes : c'est d'elle que se compte « il y a 2 min ». */
  protected readonly maintenant = signal(0);

  // « Brancher un outil » : l'outil choisi (son code), son rôle, et ce que la dernière copie a donné.
  protected readonly ouvert = signal(false);
  protected readonly outil = signal('');
  protected readonly role = signal('');
  protected readonly copie = signal<'' | 'ok' | 'refusee'>('');
  private readonly categoriesOuvertes = computed(() => this.suite()?.roles.find((r) => r.nom === this.role())?.ouvre ?? []);
  protected readonly toutes = computed(() => (this.suite()?.categories ?? []).reduce((n, c) => n + c.commandes.length, 0));
  protected readonly ouvertes = computed(() =>
    (this.suite()?.categories ?? []).reduce((n, c) => n + (this.ouvre(c.nom) ? c.commandes.length : 0), 0),
  );
  /** La ligne qui lance le programme de ce PC en serveur MCP, pour cet outil et par ce rôle. */
  protected readonly ligne = computed(() => `"${this.suite()?.commande}" mcp --role ${this.role()} --for ${this.outil()}`);
  protected readonly pourClaudeCode = computed(() => `claude mcp add references-style-${this.outil().toLowerCase()} -- ${this.ligne()}`);

  constructor() {
    void this.coeur.appeler<Suite>('roles').then((suite) => this.suite.set(suite));
    void this.charger();
    // Le journal bouge pendant qu'on regarde : l'écran le relit toutes les cinq secondes.
    const reveil = setInterval(() => void this.charger(), 5000);
    inject(DestroyRef).onDestroy(() => clearInterval(reveil));
  }

  protected voir(periode: Periode) {
    this.periode.set(periode);
    void this.charger();
  }

  protected choisir(outil: string, role: string) {
    this.outil.set(outil);
    this.role.set(role);
    this.copie.set('');
  }

  protected ouvre(categorie: string) {
    return this.categoriesOuvertes().includes(categorie);
  }

  protected async copier(texte: string) {
    try {
      await navigator.clipboard.writeText(texte);
      this.copie.set('ok');
    } catch {
      this.copie.set('refusee');
    }
  }

  /** Les IA ou les outils différents de la période, par leur nom ; qui n'a rien dit n'en a pas. */
  protected noms(cle: 'ia' | 'pour') {
    const dits = (this.tableau()?.venus ?? []).map((v) => v[cle]).filter((nom) => nom !== INCONNU);
    return [...new Set(dits)].sort().join(', ');
  }

  /** « 🎞️ Studio Motion SM » ; un code que la suite ne connaît pas reste tel quel. */
  protected nomDe(pour: string) {
    if (pour === INCONNU) return this.m().outilNonPresente;
    const outil = this.suite()?.outils.find((o) => o.code === pour);
    return outil ? `${outil.emoji} ${outil.nom} ${pour}` : pour;
  }

  protected bilan(v: Tableau['venus'][number]) {
    const m = this.m();
    const role = v.role === INCONNU ? m.roleNonDit(this.suite()?.sans_role ?? '') : m.roleDit(v.role);
    const plus = [v.propositions ? `💡 ${v.propositions}` : '', v.refus ? `⛔ ${v.refus}` : ''];
    return [role, m.nAppels(v.appels), `📥 ${m.nPris(v.pris)}`, `📤 ${m.nDeposes(v.deposes)}`, ...plus].filter(Boolean).join(' · ');
  }

  protected pourQui(par: { pour: string; appels: number }[]) {
    return par.map((p) => `${p.pour === INCONNU ? this.m().nonPresente : p.pour} ${p.appels}`).join(' · ');
  }

  /** L'heure exacte d'un appel, à l'heure de ce PC. */
  protected heure(t: number) {
    return new Date(t * 1000).toLocaleString(this.m().code);
  }

  private async charger() {
    const maintenant = Math.floor(Date.now() / 1000);
    const recul = PERIODES[this.periode()];
    const tableau = await this.coeur.appeler<Tableau>('appels', { depuis: recul ? maintenant - recul : 0 });
    if (tableau) {
      this.maintenant.set(maintenant);
      this.tableau.set(tableau);
    }
  }
}
