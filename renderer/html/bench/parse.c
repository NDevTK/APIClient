/* Lexbor's half of compare.mjs: parses each page given and writes the processor time a parse took. The hooks of the C
   engine do nothing here, so this is the parser alone. */
#include <malloc.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include "lexbor/dom/capture.h"
#include "lexbor/dom/dom.h"
#include "lexbor/html/html.h"
#include "lexbor/html/interfaces/template_element.h"

void lxb_dom_capture_character_data(lxb_dom_character_data_t *data) { (void)data; }
void lxb_dom_capture_stamp(lxb_dom_node_t *node) { node->generation = 0; node->timeline = 0; }
void lxb_dom_capture_insert(lxb_dom_node_t *parent, lxb_dom_node_t *node) { (void)parent; (void)node; }
void lxb_dom_capture_remove(lxb_dom_node_t *node) { (void)node; }
void lxb_dom_capture_element_created(lxb_dom_element_t *element) { (void)element; }
void lxb_html_tree_node_created(lxb_html_tree_t *tree, lxb_dom_node_t *node) { (void)tree; (void)node; }
void lxb_html_tree_element_created(lxb_html_tree_t *tree, lxb_dom_element_t *element) { (void)tree; (void)element; }
void lxb_html_tree_node_inserted(lxb_html_tree_t *tree, lxb_dom_node_t *node) { (void)tree; (void)node; }
void lxb_html_tree_text_replacing(lxb_html_tree_t *tree, lxb_dom_character_data_t *text) { (void)tree; (void)text; }
lxb_dom_node_t *lxb_html_tree_declarative_shadow_root(lxb_html_tree_t *tree, lxb_dom_node_t *host, lxb_dom_element_t *element)
{
    (void)tree; (void)host; (void)element;
    return NULL;
}

static lxb_dom_document_t *owner(lxb_dom_document_t *document) { return document; }

static double processor(void)
{
    struct timespec t;
    clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &t);
    return t.tv_sec * 1e3 + t.tv_nsec / 1e6;
}

static lxb_html_document_t *parse(const lxb_char_t *bytes, size_t size)
{
    lxb_html_document_t *document = lxb_html_document_create();

    lxb_html_document_scripting_set(document, 1);
    if (lxb_html_document_parse(document, bytes, size) != LXB_STATUS_OK)
        exit(1);
    return document;
}

static long count(lxb_dom_node_t *root)
{
    long nodes = 0;

    for (lxb_dom_node_t *node = root; node;) {
        nodes++;
        if (node->first_child) {
            node = node->first_child;
            continue;
        }
        while (node != root && !node->next)
            node = node->parent;
        node = node == root ? NULL : node->next;
    }
    return nodes;
}

int main(int argc, char **argv)
{
    lxb_html_template_contents_owner_set(owner);
    /* The memory of one parse serves the next, as in this crate's heap and in an engine's linear memory: without this a third
       of the time of some pages is the system's, for pages of memory given back and taken again. */
    mallopt(M_TRIM_THRESHOLD, 1 << 30);
    mallopt(M_MMAP_THRESHOLD, 1 << 30);
    mallopt(M_TOP_PAD, 1 << 26);
    for (int i = 1; i < argc; i++) {
        FILE *f = fopen(argv[i], "rb");
        if (!f)
            return 1;
        fseek(f, 0, SEEK_END);
        long size = ftell(f), parses = 0;
        rewind(f);
        lxb_char_t *bytes = malloc(size + 1);
        if (fread(bytes, 1, size, f) != (size_t)size)
            return 1;
        fclose(f);
        size_t used = mallinfo2().uordblks + mallinfo2().hblkhd;
        lxb_html_document_t *document = parse(bytes, size);
        long held = (mallinfo2().uordblks + mallinfo2().hblkhd - used) / 1024, nodes = count(lxb_dom_interface_node(document));
        lxb_html_document_destroy(document);
        double begin = processor(), took = 0;
        while (took < 1000) {
            for (int n = 0; n < 10; n++)
                lxb_html_document_destroy(parse(bytes, size));
            parses += 10;
            took = processor() - begin;
        }
        printf("%.3f ms %ld nodes %ld KB held %ld parses\n", took / parses, nodes, held, parses);
        free(bytes);
    }
    return 0;
}
