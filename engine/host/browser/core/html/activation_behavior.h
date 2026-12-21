/* DOM §2.9's activation behavior of the HTML elements that define one, with its legacy-pre-activation and
   legacy-canceled-activation behaviors: the one claim on core/events/event_target.h's EventActivation. See
   activation_behavior.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_ACTIVATION_BEHAVIOR_H
#define ENGINE_HOST_BROWSER_CORE_HTML_ACTIVATION_BEHAVIOR_H

/* Claims it for the agent, and gives it back. */
void activation_behavior_declare(void);
void activation_behavior_free(void);

#endif
