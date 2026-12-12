#ifndef JOKER_CORE_H
#define JOKER_CORE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct JokerEngine JokerEngine;

JokerEngine *jg_engine_create(const char *sealed_profile_hex);
void jg_engine_destroy(JokerEngine *engine);
void jg_string_free(char *ptr);

char *jg_get_state_json(JokerEngine *engine);
char *jg_export_sealed_profile(JokerEngine *engine);
char *jg_get_sealed_meta(JokerEngine *engine, uint32_t kind);
char *jg_get_probability_tables_json(JokerEngine *engine);
char *jg_get_hint_json(JokerEngine *engine);
char *jg_simulate_level(JokerEngine *engine, uint32_t level, uint32_t runs);

char *jg_action_start_level(JokerEngine *engine, uint32_t level);
char *jg_action_start_endless(JokerEngine *engine, uint64_t now_unix);
char *jg_endless_tick(JokerEngine *engine, uint64_t elapsed_ms);
char *jg_action_claim_achievement(JokerEngine *engine, uint32_t id);
char *jg_action_quit_level(JokerEngine *engine);
char *jg_action_swap(JokerEngine *engine, uint32_t a, uint32_t b);
char *jg_action_hammer(JokerEngine *engine, uint32_t cell);
char *jg_action_shuffle(JokerEngine *engine);
char *jg_action_extra_moves(JokerEngine *engine);
char *jg_action_buy_booster(JokerEngine *engine, uint32_t kind);
char *jg_action_buy_upgrade(JokerEngine *engine, uint32_t track);
char *jg_action_buy_theme(JokerEngine *engine, uint32_t theme_id);
char *jg_action_select_theme(JokerEngine *engine, uint32_t theme_id);
char *jg_action_tutorial_seen(JokerEngine *engine);
char *jg_action_reset_progress(JokerEngine *engine);

#ifdef __cplusplus
}
#endif

#endif
